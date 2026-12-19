import asyncio
import os
import sys
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def test():
    server = StdioServerParameters(command=sys.executable, args=["mcp-server/server.py"],
                                   env={"SCREENHUD_HOME": os.environ["SCREENHUD_HOME"]})
    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()
            tools = await session.list_tools()
            assert {t.name for t in tools.tools} == {"status", "control", "annotate"}
            status = await session.call_tool("status", {})
            assert not status.isError, status
            key = status.structuredContent["displays"][0]["key"]
            rejected = await session.call_tool("control", {"instance_id": 1, "action": "start"})
            assert rejected.isError
            note = await session.call_tool("annotate", {"display_key": key, "text": "Screen HUD test", "ttl_ms": 300})
            assert not note.isError
            result = await session.call_tool("control", {"instance_id": 2, "action": "show"})
            assert not result.isError, result
            assert not result.structuredContent["states"]["2"]["hidden"]
            print("MCP smoke passed")


asyncio.run(test())
