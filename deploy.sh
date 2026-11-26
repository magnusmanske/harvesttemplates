#!/usr/bin/env bash
# Delopy and restart toolforge services
ssh login.toolforge.org 'become harvesttemplates bash -lc "cd ~/harvesttemplates/ && git pull && ./build.sh && webservice restart && echo \"OK\""'
