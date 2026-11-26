use super::*;
use crate::auth::{OAuth, Token};
use crate::config::{OauthConfig, Secret};
use crate::harvest::JobSpec;
use crate::storage::{Owner, RowSort};
use crate::test_support::{mock, test_app, test_store, world};
use crate::value::TransformSpec;
use serde_json::json;
use wikimisc::entity_id::PropertyId;

const OWNER: u64 = 7;

fn spec() -> JobSpec {
    JobSpec {
        property: Some(PropertyId::new(345)),
        template: "IMDb title".into(),
        parameters: vec!["1".into()],
        transform: TransformSpec { add_prefix: "tt".into(), ..Default::default() },
        ..Default::default()
    }
}

fn editor(url: &str) -> Editor {
    let config = OauthConfig { client_id: "c".into(), client_secret: Secret::from("s"), callback_url: "x".into() };
    let token = Token { access: Secret::from("A"), refresh: None, expires_at: crate::storage::now() + 3600 };
    let tokens = std::sync::Arc::new(crate::auth::TokenCache::default());
    tokens.replace(OWNER, token);
    Editor::new(OAuth::with_base(reqwest::Client::new(), &config, url), url.to_string(), OWNER, tokens)
}

#[tokio::test]
async fn load_preview_and_edit() {
    let (server, _) = world().await;
    let page = |id: u64, title: &str, item: Option<&str>| json!({"pageid": id, "ns": 0, "title": title, "lastrevid": id * 10, "pageprops": item.map(|q| json!({"wikibase_item": q}))});
    mock(
        &server,
        "generator=transcludedin",
        json!({"query": {"pages": [
            page(1, "Shawshank", Some("Q1")), page(2, "Already set", Some("Q2")), page(3, "No item", None)
        ]}}),
    )
    .await;
    mock(
        &server,
        "p%3AP345",
        json!({"results": {"bindings": [
            {"item": {"type": "uri", "value": "http://www.wikidata.org/entity/Q2"}}
        ]}}),
    )
    .await;
    mock(
        &server,
        "prop=revisions",
        json!({"query": {"pages": [
            {"pageid": 1, "revisions": [{"revid": 11, "slots": {"main": {"content": "{{IMDb title|0111161}}"}}}]}
        ]}}),
    )
    .await;
    mock(&server, "meta=tokens", json!({"query": {"tokens": {"csrftoken": "t+\\"}}})).await;
    mock(&server, "action=wbeditentity", json!({"success": 1})).await;

    let (_db, store) = test_store().await;
    let sessions = tempfile::tempdir().unwrap();
    let app = test_app(store, &server.uri(), sessions.path());
    let owner = Owner { id: OWNER, name: "Tester".into() };
    let run_id = app.store.create_run(&owner, &spec(), None).await.unwrap();
    let prepare = || Job::prepare(&app.clients, spec());

    let claim = app.runs.claim(run_id, OWNER, 2).unwrap();
    load(app.clone(), run_id, prepare().await.unwrap(), claim).await;
    let run = app.store.run(run_id).await.unwrap().unwrap();
    assert_eq!(run.status, RunStatus::Ready, "{:?}", run.message);
    assert_eq!(
        run.excluded.clone().unwrap(),
        json!({"not_in_category": 0, "not_in_list": 0, "not_in_petscan": 0, "not_in_sparql": 0, "no_item": 1, "not_instance": 0, "already_set": 1})
    );
    assert_eq!(app.store.counts(run_id).await.unwrap().pending, 1);

    let claim = app.runs.claim(run_id, OWNER, 2).unwrap();
    Worker::new(app.clone(), run.clone(), prepare().await.unwrap(), Mode::Preview, claim).run().await;
    let row = &app.store.rows(run_id, None, RowSort::Seq, false, 0, 10).await.unwrap()[0];
    assert_eq!((row.status, row.value.as_deref()), (RowStatus::Ready, Some("tt0111161")));
    assert_eq!(app.store.run(run_id).await.unwrap().unwrap().status, RunStatus::Ready);
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|r| !String::from_utf8_lossy(&r.body).contains("wbeditentity"))
    );

    let claim = app.runs.claim(run_id, OWNER, 2).unwrap();
    let mode = Mode::Edit(Box::new(editor(&server.uri())));
    Worker::new(app.clone(), run, prepare().await.unwrap(), mode, claim).run().await;
    let row = &app.store.rows(run_id, None, RowSort::Seq, false, 0, 10).await.unwrap()[0];
    assert_eq!((row.status, row.item.as_deref()), (RowStatus::Done, Some("Q1")));
    let run = app.store.run(run_id).await.unwrap().unwrap();
    assert_eq!(run.status, RunStatus::Done);
    assert!(!app.runs.is_active(run_id), "the claim is released");

    let edits: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .filter(|b| b.contains("wbeditentity"))
        .collect();
    assert_eq!(edits.len(), 1);
    let summary = urlencoding::decode(&edits[0].replace('+', " ")).unwrap().into_owned();
    assert!(summary.contains(&format!("editgroups/b/harvesttemplates/{}", run.editgroup)), "{summary}");
}

#[tokio::test]
async fn two_properties_from_one_template() {
    use crate::harvest::spec::ExtraProperty;
    let (server, _) = world().await;
    mock(
        &server,
        "generator=transcludedin",
        json!({"query": {"pages": [
            {"pageid": 1, "ns": 0, "title": "Shawshank", "lastrevid": 10, "pageprops": {"wikibase_item": "Q1"}}
        ]}}),
    )
    .await;
    mock(&server, "prop=revisions&rvprop=ids", json!({"query": {"pages": [
        {"pageid": 1, "revisions": [{"revid": 11, "slots": {"main": {"content": "{{IMDb title|0111161|place=[[Paris]]}}"}}}]}
    ]}}))
    .await;
    let (_db, store) = test_store().await;
    let sessions = tempfile::tempdir().unwrap();
    let app = test_app(store, &server.uri(), sessions.path());
    let spec = JobSpec {
        extra_properties: vec![ExtraProperty { property: PropertyId::new(19), parameters: vec!["place".into()] }],
        ..spec()
    };
    let owner = Owner { id: OWNER, name: "Tester".into() };
    let run_id = app.store.create_run(&owner, &spec, None).await.unwrap();
    let job = Job::prepare(&app.clients, spec.clone()).await.unwrap();
    assert_eq!(job.field_count(), 2);
    load(app.clone(), run_id, job, app.runs.claim(run_id, OWNER, 2).unwrap()).await;
    let run = app.store.run(run_id).await.unwrap().unwrap();
    assert_eq!(run.excluded.as_ref().unwrap()["already_set"], 0, "no pre-filter with several properties");
    let claim = app.runs.claim(run_id, OWNER, 2).unwrap();
    Worker::new(app.clone(), run, Job::prepare(&app.clients, spec).await.unwrap(), Mode::Preview, claim).run().await;
    let rows = app.store.rows(run_id, None, RowSort::Seq, false, 0, 10).await.unwrap();
    let got: Vec<(u8, RowStatus, Option<&str>)> =
        rows.iter().map(|r| (r.field, r.status, r.value.as_deref())).collect();
    assert_eq!(got, [(0, RowStatus::Ready, Some("tt0111161")), (1, RowStatus::Ready, Some("Q90"))]);
}
