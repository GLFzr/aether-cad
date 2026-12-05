#!/usr/bin/env python
import sys, json
sys.path.insert(0, "G:/newcad/target/deep-c/tools")
import dt

srv = dt.Server(dt.EXE_DEFAULT, 7911, "def")
try:
    st, data, t = srv.req("POST", "/api/mcp",
                          json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}).encode())
    j = json.loads(data)
    tools = j["result"]["tools"]
    print("n_tools =", len(tools))
    for t in tools:
        req = t.get("inputSchema", {}).get("required", [])
        props = list((t.get("inputSchema", {}).get("properties") or {}).keys())
        print("- %-40s req=%s props=%s" % (t["name"], req, props))
        print("   ", (t.get("description") or "").replace("\n", " ")[:200])
finally:
    srv.close()
