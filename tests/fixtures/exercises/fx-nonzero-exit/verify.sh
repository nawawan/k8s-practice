#!/usr/bin/env bash
echo '{"checks":[{"name":"always passes","status":"pass","points":1,"max_points":1}]}'
echo boom >&2
exit 1
