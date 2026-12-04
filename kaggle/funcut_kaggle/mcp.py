#!/usr/bin/env python3
"""The MCP client: newline-delimited JSON-RPC 2.0 over the server's stdio.

The wire is the one `scripts/auto_director.py` already speaks, and the
contract it keeps is the same: stdout carries only protocol, the replies
match their ids, and the notifications between them — an export's frame
count, a model download's percent — are stepped over, never mistaken for
an answer. Here they are also kept: the Studio's live log reads them, so a
twenty-minute spine run says what it is doing instead of holding its breath.

The client never times out a call. The server bounds every tool by its own
limit (`auto_edit` 3600 s, the renders 300-600 s, the rest 60 s); a client
clock under that is a healthy run killed at its most interesting minute.
"""

from __future__ import annotations

import json
import shlex
import subprocess
import threading
import time
from collections import deque
from typing import Any, Callable


class McpError(RuntimeError):
    """A tool refused, or the server closed its stdout."""


class McpStdio:
    """One `concat --mcp headless` child, thread-safe for the Studio's tabs."""

    def __init__(self, command: str, env: dict[str, str] | None = None,
                 on_notification: Callable[[dict[str, Any]], None] | None = None) -> None:
        self._next_id = 1
        self._lock = threading.RLock()
        self._notifications: deque[dict[str, Any]] = deque(maxlen=400)
        self._on_notification = on_notification
        self._child = subprocess.Popen(
            shlex.split(command),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,  # the server's own logs are not the protocol
            text=True,
            bufsize=1,
            env=env,
        )
        self._alive = True

    # -- wire ----------------------------------------------------------------

    def _send(self, payload: dict[str, Any]) -> None:
        assert self._child.stdin is not None
        self._child.stdin.write(json.dumps(payload) + "\n")
        self._child.stdin.flush()

    def _receive(self, want_id: int) -> dict[str, Any]:
        assert self._child.stdout is not None
        for line in self._child.stdout:
            line = line.strip()
            if not line:
                continue
            try:
                reply = json.loads(line)
            except ValueError:
                continue
            if reply.get("id") == want_id:
                return reply
            # A notification between the replies: kept for the live log,
            # never mistaken for one.
            self._notifications.append({"at": time.time(), **reply})
            if self._on_notification:
                try:
                    self._on_notification(reply)
                except Exception:
                    pass
        self._alive = False
        raise McpError("the MCP server closed its stdout")

    # -- session -------------------------------------------------------------

    def start(self) -> dict[str, Any]:
        """The initialize handshake every MCP session opens with."""
        with self._lock:
            reply_id = self._next_id
            self._next_id += 1
            self._send({
                "jsonrpc": "2.0",
                "id": reply_id,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": {"name": "funcut-kaggle-studio", "version": "1.0"},
                },
            })
            reply = self._receive(reply_id)
            if "error" in reply:
                raise McpError(f"initialize refused: {reply['error']}")
            self._send({"jsonrpc": "2.0", "method": "notifications/initialized"})
            return reply.get("result", {})

    def request(self, method: str, params: dict[str, Any]) -> Any:
        """One arbitrary JSON-RPC request, for `tools/list` above all."""
        with self._lock:
            reply_id = self._next_id
            self._next_id += 1
            self._send({"jsonrpc": "2.0", "id": reply_id, "method": method, "params": params})
            reply = self._receive(reply_id)
            if "error" in reply:
                raise McpError(f"{method}: {reply['error'].get('message')}")
            return reply.get("result")

    def call(self, tool: str, arguments: dict[str, Any] | None = None) -> Any:
        """One `tools/call`; a tool error is a McpError carrying its words."""
        with self._lock:
            reply_id = self._next_id
            self._next_id += 1
            self._send({
                "jsonrpc": "2.0",
                "id": reply_id,
                "method": "tools/call",
                "params": {"name": tool, "arguments": arguments or {}},
            })
            reply = self._receive(reply_id)
            if "error" in reply:
                raise McpError(f"{tool}: {reply['error'].get('message')}")
            result = reply.get("result", {})
            if result.get("isError"):
                text = " ".join(part.get("text", "") for part in result.get("content", []))
                # A reply over the wire's own text ceiling sends its whole
                # JSON as `structuredContent` and a truncation note as the
                # text half - a failed run's terminal answer is exactly the
                # reply that crosses the ceiling (it carries the report and
                # the receipt), so the structured half rides the error's
                # words too and a watcher can recover it instead of reading
                # the note.
                structured = result.get("structuredContent")
                if isinstance(structured, dict):
                    text = text + " " + json.dumps(structured, ensure_ascii=False)
                raise McpError(f"{tool}: {text or 'the tool failed'}")
            return _content_json(result)

    # -- observation ----------------------------------------------------------

    def drain_notifications(self) -> list[dict[str, Any]]:
        """The notifications seen since the last drain, oldest first."""
        with self._lock:
            kept = list(self._notifications)
            self._notifications.clear()
        return kept

    @property
    def alive(self) -> bool:
        return self._alive and self._child.poll() is None

    def close(self) -> None:
        if self._child.stdin is not None:
            try:
                self._child.stdin.close()
            except OSError:
                pass
        self._child.terminate()
        try:
            self._child.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self._child.kill()
            try:
                self._child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
        finally:
            for stream in (self._child.stdout, self._child.stderr):
                if stream is not None:
                    try:
                        stream.close()
                    except OSError:
                        pass
        self._alive = False


def _content_json(result: dict[str, Any]) -> Any:
    """The reply's structured half when it has one, else its first text
    part as JSON when it parses, else as text.

    A reply over the wire's own text ceiling (64 KiB) stops its text half
    early with a note that says so - the whole JSON travels as
    `structuredContent`. Reading that first is what keeps a 67 KB terminal
    answer (a failed run carries its report and receipt) from arriving as
    the truncation note.
    """
    structured = result.get("structuredContent")
    if isinstance(structured, (dict, list)):
        return structured
    for part in result.get("content", []):
        if part.get("type") == "text":
            text = part.get("text", "")
            try:
                return json.loads(text)
            except ValueError:
                return text
    return None


def notification_line(note: dict[str, Any]) -> str:
    """One notification as a line the live log can show."""
    method = note.get("method", "")
    params = note.get("params", {}) or {}
    if not method:
        return ""
    bits = [f"{method}"]
    for key in ("stage", "frame", "total", "percent", "state", "path", "message", "tool"):
        if key in params:
            bits.append(f"{key}={params[key]}")
    line = " ".join(bits)
    stamp = time.strftime("%H:%M:%S", time.localtime(note.get("at", time.time())))
    return f"[{stamp}] {line}"
