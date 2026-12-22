#!/bin/sh
# Exits 0 when a workflow run failed only because GitHub never started its job on a runner (no
# macOS machine free, or a runner configuration GitHub refused), and 1 otherwise, so a real build or
# test failure is never retried.
#
#   .github/scripts/no-runner.sh <owner/repo> <run id>
set -eu
REPO=$1
RUN=$2
for job in $(gh api "repos/$REPO/actions/runs/$RUN/jobs" -q '.jobs[] | select(.conclusion != "success") | .id'); do
    if gh api "repos/$REPO/check-runs/$job/annotations" -q '.[].message' |
        grep -qE 'not acquired by Runner|is not supported'; then
        exit 0
    fi
done
exit 1
