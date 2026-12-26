((keys - ["version","notes","pub_date","platforms"]) | length == 0) and
  .version == $v and (.notes | type == "string" and test("\\S")) and
  (has("pub_date") == false or
    (.pub_date | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{3}Z$") and
     (.[0:19] + "Z" | fromdateiso8601 | todateiso8601) == (.[0:19] + "Z"))) and
  ((.platforms | keys) == ["darwin-aarch64"] or (.platforms | keys) == ["darwin-aarch64","windows-x86_64"])
