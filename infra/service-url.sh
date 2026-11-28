#!/usr/bin/env bash
set -euo pipefail

if [[ ${1:-} == -h || ${1:-} == --help ]]; then
  echo 'Usage: infra/service-url.sh SERVICE [AWS CLI options]'
  exit 0
fi

if [[ ! ${1:-} =~ ^[a-z][a-z0-9-]*$ ]]; then
  echo 'Usage: infra/service-url.sh SERVICE [AWS CLI options]' >&2
  exit 2
fi

service=$1
shift

url=$(AWS_PAGER='' aws cloudformation describe-stacks \
  "$@" \
  --stack-name "Service-$service" \
  --query 'Stacks[0].Outputs[?OutputKey==`PublicUrl`].OutputValue | [0]' \
  --output text)

if [[ $url != https://?* || $url =~ [[:space:]] ]]; then
  printf 'No public HTTPS URL found for Service-%s.\n' "$service" >&2
  exit 1
fi

printf '%s\n' "$url"
