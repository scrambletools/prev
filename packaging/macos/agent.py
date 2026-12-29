"""Runs prev on a Mac through `prev --mcp`, as an agent does."""

import json
import subprocess
import threading
import time


def run(*command, **options):
    return subprocess.run([str(part) for part in command], capture_output=True, text=True, **options)


def wait_for(condition, seconds=30):
    end = time.time() + seconds
    while time.time() < end:
        found = condition()
        if found:
            return found
        time.sleep(0.25)
    return condition()


class Agent:
    """An agent connected to `prev --mcp`."""

    def __init__(self, program, name):
        self.process = subprocess.Popen(
            [str(program), "--mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )
        self.answers, self.next = {}, 0
        threading.Thread(target=self.read, daemon=True).start()
        self.ask("initialize", {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": name, "version": "1"},
        })
        self.send({"method": "notifications/initialized"})

    def read(self):
        for line in self.process.stdout:
            message = json.loads(line)
            if "id" in message:
                self.answers[message["id"]] = message

    def send(self, message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def ask(self, method, params):
        self.next += 1
        id = self.next
        self.send({"id": id, "method": method, "params": params})
        if not wait_for(lambda: id in self.answers or self.process.poll() is not None):
            raise SystemExit(f"no answer to {method} {params}")
        if id not in self.answers:
            raise SystemExit(f"prev --mcp ended with {self.process.returncode}")
        return self.answers[id]

    def call(self, tool, **arguments):
        """Whether the tool worked, and what it said."""
        answer = self.ask("tools/call", {"name": tool, "arguments": arguments})
        result = answer.get("result", {})
        text = json.dumps(answer.get("error") or result, ensure_ascii=False)
        return "error" not in answer and not result.get("isError"), text

    def close(self):
        self.process.stdin.close()
        self.process.wait(10)

    def windows(self):
        answer = self.ask("tools/call", {"name": "list_windows", "arguments": {}})["result"]
        listed = answer.get("structuredContent") or json.loads(answer["content"][0]["text"])
        return listed["windows"]

    def window_of(self, file):
        """The number of the window showing the file named."""
        return next((w["window"] for w in self.windows() if file in (w["file"] or "")), None)
