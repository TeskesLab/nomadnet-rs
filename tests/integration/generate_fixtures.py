#!/usr/bin/env python3
"""Generate test fixtures for nomadnet-rs integration tests.

Uses the vendored CBOR library from the Python NomadNet project to produce
binary fixtures that the Rust tests load and validate.

Usage:
    python3 generate_fixtures.py [--output-dir ../fixtures]

No external dependencies required — only uses the vendored cbor.py and
standard library modules.
"""

import sys
import os
import json
import struct
import hashlib
import argparse
import importlib.util

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))

NOMADNET_DIR = os.path.join(SCRIPT_DIR, "..", "..", "..", "NomadNet", "nomadnet")
VENDOR_DIR = os.path.join(NOMADNET_DIR, "vendor")
UTIL_PATH = os.path.join(NOMADNET_DIR, "util.py")

cbor = None
sanitize_name = None
strip_modifiers = None
strip_control_re = None


def _init_nomadnet_modules():
    global cbor, sanitize_name, strip_modifiers, strip_control_re
    sys.path.insert(0, VENDOR_DIR)
    import cbor as _cbor
    cbor = _cbor
    spec = importlib.util.spec_from_file_location("util", UTIL_PATH)
    util_mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(util_mod)
    sanitize_name = util_mod.sanitize_name
    strip_modifiers = util_mod.strip_modifiers
    strip_control_re = util_mod.STRIP_CONTROL_RE

def parse_args():
    import argparse
    p = argparse.ArgumentParser(description="Generate integration test fixtures")
    p.add_argument("--nomadnet-dir",
                   default=os.path.join(SCRIPT_DIR, "..", "..", "..", "NomadNet"),
                   help="Path to the NomadNet Python repo root")
    p.add_argument("--output-dir", default=os.path.join(SCRIPT_DIR, "..", "fixtures"),
                   help="Output directory for fixtures")
    return p.parse_args()


def cbor_encode(obj):
    return cbor.encode(obj, sort_keys=True)

# ─── RRC Constants (matching Python RRC.py) ──────────────────────────────
K_V, K_T, K_ID, K_TS, K_SRC = 0, 1, 2, 3, 4
K_ROOM, K_BODY, K_NICK = 5, 6, 7

T_HELLO, T_WELCOME = 1, 2
T_JOIN, T_JOINED = 10, 11
T_PART, T_PARTED = 12, 13
T_MSG, T_NOTICE, T_ACTION = 20, 21, 22
T_PING, T_PONG = 30, 31
T_ERROR = 40
T_RESOURCE_ENVELOPE = 50

B_HELLO_NAME, B_HELLO_VER, B_HELLO_CAPS = 0, 1, 2
B_WELCOME_HUB, B_WELCOME_VER, B_WELCOME_CAPS, B_WELCOME_LIMITS = 0, 1, 2, 3
L_MAX_NICK, L_MAX_ROOM, L_MAX_MSG, L_MAX_ROOMS, L_RATE = 0, 1, 2, 3, 4
CAP_RESOURCE_ENVELOPE, CAP_ACTION = 0, 1
B_RES_ID, B_RES_KIND, B_RES_SIZE, B_RES_SHA256, B_RES_ENCODING = 0, 1, 2, 3, 4

# ─── Directory Constants (matching Python Directory.py) ─────────────────
WARNING, UNTRUSTED, UNKNOWN, TRUSTED = 0x00, 0x01, 0x02, 0xFF
DIRECT, PROPAGATED = 0x01, 0x02

# ─── Helpers ─────────────────────────────────────────────────────────────
def write_file(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if isinstance(data, bytes):
        with open(path, "wb") as f:
            f.write(data)
    else:
        with open(path, "w") as f:
            f.write(data)

def make_envelope(msg_type, src, room=None, body=None, nick=None, mid=None, ts=None):
    env = {
        K_V: 1,
        K_T: int(msg_type),
        K_ID: mid or b"\x00" * 8,
        K_TS: ts or 1700000000000,
        K_SRC: src,
    }
    if room is not None:
        env[K_ROOM] = room
    if body is not None:
        env[K_BODY] = body
    if nick is not None and nick != "":
        env[K_NICK] = nick
    return env


# ─── RRC Fixtures ────────────────────────────────────────────────────────
def generate_rrc(out):
    rrc_dir = os.path.join(out, "rrc")
    peer = b"\xab" * 32
    roster = "members in general: Alice (ABABABABABAB), " + "cd" * 32
    packets = [
        make_envelope(T_NOTICE, bytes(16), body=roster),
        make_envelope(T_JOINED, bytes(16), "general", [peer]),
        make_envelope(T_MSG, peer, "general", "hello", "Bob"),
        make_envelope(T_ACTION, peer, "general", "waves", "Carol"),
        make_envelope(T_PARTED, bytes(16), "general", [peer]),
        make_envelope(T_NOTICE, bytes(16), body="members in general: (none)"),
    ]
    write_file(os.path.join(rrc_dir, "who_prefix.json"),
               json.dumps([cbor_encode(p).hex() for p in packets], indent=2) + "\n")
    fragments = ["Registered public rooms:", "  Radio -  T\u0301alk - FM ", "  Music", "  RADIO"]
    packets = [make_envelope(T_NOTICE, bytes(16), body=line) for line in fragments]
    write_file(os.path.join(rrc_dir, "list_fragments.json"),
               json.dumps([cbor_encode(p).hex() for p in packets], indent=2) + "\n")
    limits = []
    for kib in (None, 0, 1, 512):
        maximum = 262144 if kib is None else kib * 1024
        for size in sorted({0, 1, maximum, maximum + 1, max(0, maximum - 1)}):
            limits.append([kib, size, not (maximum <= 0 or size > maximum)])
    write_file(os.path.join(rrc_dir, "resource_limits.json"), json.dumps(limits) + "\n")
    src = b"\xaa\xbb\xcc\xdd" * 4  # 16-byte identity hash

    # HELLO
    hello = make_envelope(T_HELLO, src, body={
        B_HELLO_NAME: "nomadnet",
        B_HELLO_VER: "0.1",
        B_HELLO_CAPS: {CAP_RESOURCE_ENVELOPE: True, CAP_ACTION: True},
    })
    write_file(os.path.join(rrc_dir, "rrc_hello.cbor"), cbor_encode(hello))

    # WELCOME
    welcome = make_envelope(T_WELCOME, src, body={
        B_WELCOME_HUB: "TestHub",
        B_WELCOME_VER: "0.1",
        B_WELCOME_CAPS: {CAP_RESOURCE_ENVELOPE: True, CAP_ACTION: True},
        B_WELCOME_LIMITS: {
            L_MAX_NICK: 32,
            L_MAX_ROOM: 64,
            L_MAX_MSG: 350,
            L_MAX_ROOMS: 32,
            L_RATE: 240,
        },
    })
    write_file(os.path.join(rrc_dir, "rrc_welcome.cbor"), cbor_encode(welcome))

    # JOIN
    join = make_envelope(T_JOIN, src, room="general", nick="alice")
    write_file(os.path.join(rrc_dir, "rrc_join.cbor"), cbor_encode(join))

    # JOINED (server confirmation)
    joined = make_envelope(T_JOINED, src, room="general", body=[src], nick="alice")
    write_file(os.path.join(rrc_dir, "rrc_joined.cbor"), cbor_encode(joined))

    # MSG
    msg = make_envelope(T_MSG, src, room="general", body="Hello world!", nick="alice")
    write_file(os.path.join(rrc_dir, "rrc_msg.cbor"), cbor_encode(msg))

    action = make_envelope(T_ACTION, src, room="general", body="waves hello", nick="alice")
    write_file(os.path.join(rrc_dir, "rrc_action.cbor"), cbor_encode(action))

    # NOTICE
    full_list = "Registered public rooms:\nRa\u0301dio - T\u0301alk - FM\n#MUSIC\nNews - \u0301\nBo\u0301oks\nRadio - Live\u0301"
    write_file(os.path.join(rrc_dir, "list_clean.bin"),
               cbor_encode(make_envelope(T_NOTICE, bytes(16), body=full_list)))
    notice = make_envelope(T_NOTICE, src, room="general", body="alice joined the room")
    write_file(os.path.join(rrc_dir, "rrc_notice.cbor"), cbor_encode(notice))

    replies = {
        "list": "Registered public rooms:\ngeneral - General chat\n#random",
        "who": "members in general: bb00aaff00112233445566778899aabb, Alice (bb00aaff0011)",
    }
    for command, text in replies.items():
        packet = make_envelope(T_NOTICE, src, room="general", body=text)
        write_file(os.path.join(rrc_dir, f"{command}_notice.cbor"), cbor_encode(packet))
        write_file(os.path.join(rrc_dir, f"{command}_resource.bin"), text.encode("utf-8"))

    motd_notice = make_envelope(T_NOTICE, src, body="Welcome to TestHub")
    write_file(os.path.join(rrc_dir, "rrc_motd_notice.cbor"), cbor_encode(motd_notice))

    # PART
    part = make_envelope(T_PART, src, room="general", nick="alice")
    write_file(os.path.join(rrc_dir, "rrc_part.cbor"), cbor_encode(part))

    # PARTED
    parted = make_envelope(T_PARTED, src, room="general", body=[src], nick="alice")
    write_file(os.path.join(rrc_dir, "rrc_parted.cbor"), cbor_encode(parted))

    # PING
    ping = make_envelope(T_PING, src)
    write_file(os.path.join(rrc_dir, "rrc_ping.cbor"), cbor_encode(ping))

    # PONG
    pong = make_envelope(T_PONG, src)
    write_file(os.path.join(rrc_dir, "rrc_pong.cbor"), cbor_encode(pong))

    # ERROR
    error = make_envelope(T_ERROR, src, body="Room does not exist")
    write_file(os.path.join(rrc_dir, "rrc_error.cbor"), cbor_encode(error))

    # RESOURCE ENVELOPE
    resource_id = b"\x01" * 16
    sha = hashlib.sha256(b"test resource data").digest()
    res_env = make_envelope(T_RESOURCE_ENVELOPE, src, room="general", body={
        B_RES_ID: resource_id,
        B_RES_KIND: "notice",
        B_RES_SIZE: 19,
        B_RES_SHA256: sha,
        B_RES_ENCODING: "utf-8",
    })
    write_file(os.path.join(rrc_dir, "rrc_resource_envelope.cbor"), cbor_encode(res_env))

    motd_data = b"Welcome from resource"
    motd_res_env = make_envelope(T_RESOURCE_ENVELOPE, src, body={
        B_RES_ID: b"\x02" * 16,
        B_RES_KIND: "motd",
        B_RES_SIZE: len(motd_data),
        B_RES_SHA256: hashlib.sha256(motd_data).digest(),
        B_RES_ENCODING: "utf-8",
    })
    write_file(os.path.join(rrc_dir, "rrc_motd_resource_envelope.cbor"), cbor_encode(motd_res_env))
    write_file(os.path.join(rrc_dir, "rrc_motd_resource.bin"), motd_data)

    # History log: 3 concatenated CBOR entries
    h1 = {"k": "msg", "s": src, "n": "alice", "t": "Hello from history!", "ts": 1700000001000, "m": False}
    h2 = {"k": "system", "s": None, "n": None, "t": "alice joined general", "ts": 1700000002000, "m": False}
    h3 = {"k": "notice", "s": src, "n": None, "t": "Welcome to TestHub", "ts": 1700000003000, "m": False}
    history_data = cbor_encode(h1) + cbor_encode(h2) + cbor_encode(h3)
    write_file(os.path.join(rrc_dir, "rrc_history_3entries.log"), history_data)
    mixed = [dict(h1, t="old"), h1, h2, dict(h1, t="latest"), h3, 42]
    write_file(os.path.join(rrc_dir, "history_mixed.cbor"), b"".join(map(cbor_encode, mixed)))

    # Hub registry: 2 hubs
    registry = {
        "hubs": [
            {
                "hash": b"\x11\x22\x33\x44" * 4,
                "dest_name": "rrc.hub",
                "name": "TestHub",
                "rooms": ["general", "random"],
                "parted_rooms": ["dev"],
                "auto_reconnect": True,
                "auto_list": True,
                "auto_who": False,
                "nick": "alice",
            },
            {
                "hash": b"\x55\x66\x77\x88" * 4,
                "dest_name": "rrc.hub",
                "name": "OtherHub",
                "rooms": ["lobby"],
                "parted_rooms": [],
                "auto_reconnect": False,
                "auto_list": False,
                "auto_who": False,
                "nick": None,
            },
        ]
    }
    write_file(os.path.join(rrc_dir, "rrc_registry.cbor"), cbor_encode(registry))

    # Write expected values as JSON for Rust tests to validate
    expected = {
        "src_hex": src.hex(),
        "hello": {
            "type": T_HELLO,
            "body_name": "nomadnet",
            "body_ver": "0.1",
        },
        "welcome": {
            "type": T_WELCOME,
            "hub_name": "TestHub",
            "limits": {"max_nick": 32, "max_room": 64, "max_msg": 350, "max_rooms": 32, "rate": 240},
        },
        "join": {"type": T_JOIN, "room": "general", "nick": "alice"},
        "joined": {"type": T_JOINED, "room": "general", "nick": "alice"},
        "msg": {"type": T_MSG, "room": "general", "body": "Hello world!", "nick": "alice"},
        "action": {"type": T_ACTION, "room": "general", "body": "waves hello", "nick": "alice"},
        "notice": {"type": T_NOTICE, "room": "general", "body": "alice joined the room"},
        "motd": {"type": T_NOTICE, "body": "Welcome to TestHub"},
        "part": {"type": T_PART, "room": "general", "nick": "alice"},
        "parted": {"type": T_PARTED, "room": "general", "nick": "alice"},
        "ping": {"type": T_PING},
        "pong": {"type": T_PONG},
        "error": {"type": T_ERROR, "body": "Room does not exist"},
        "history_count": 3,
        "history_messages": ["Hello from history!", "alice joined general", "Welcome to TestHub"],
        "registry_hub_count": 2,
        "registry_hubs": [
            {
                "hash": (b"\x11\x22\x33\x44" * 4).hex(),
                "dest_name": "rrc.hub",
                "name": "TestHub",
                "rooms": ["general", "random"],
                "parted_rooms": ["dev"],
                "auto_reconnect": True,
                "auto_list": True,
                "auto_who": False,
                "nick": "alice",
            },
            {
                "hash": (b"\x55\x66\x77\x88" * 4).hex(),
                "dest_name": "rrc.hub",
                "name": "OtherHub",
                "rooms": ["lobby"],
                "parted_rooms": [],
                "auto_reconnect": False,
                "auto_list": False,
                "auto_who": False,
                "nick": None,
            },
        ],
    }
    write_file(os.path.join(rrc_dir, "rrc_expected.json"), json.dumps(expected, indent=2))


# ─── Directory Fixtures ──────────────────────────────────────────────────
def generate_directory(out):
    d_dir = os.path.join(out, "directory")

    hash1 = b"\xaa\xbb\xcc\xdd" * 4
    hash2 = b"\x11\x22\x33\x44" * 4
    hash3 = b"\x55\x66\x77\x88" * 4

    # Full directory with multiple entries and announce stream
    directory = {
        "entry_list": [
            (hash1, "Alice", TRUSTED, True, DIRECT, True, 0, "Met at the mesh meetup"),
            (hash2, "Bob", WARNING, False, PROPAGATED, False, 5, ""),
            (hash3, None, UNKNOWN, False, None, False, None, "Relay operator"),
        ],
        "announce_stream": [
            (1700000001.0, hash1, b"Alice Node", "node"),
            (1700000002.0, hash2, b"Bob", "peer"),
            (1700000003.0, hash3, b"", "pn"),
        ]
    }
    write_file(os.path.join(d_dir, "directory_full.cbor"), cbor_encode(directory))

    # Minimal directory (empty)
    minimal = {
        "entry_list": [],
        "announce_stream": [],
    }
    write_file(os.path.join(d_dir, "directory_minimal.cbor"), cbor_encode(minimal))

    expected = {
        "full_entry_count": 3,
        "entries": [
            {"hash_hex": hash1.hex(), "name": "Alice", "trust": TRUSTED, "hosts_node": True, "delivery": DIRECT, "identify": True, "sort_rank": 0, "notes": "Met at the mesh meetup"},
            {"hash_hex": hash2.hex(), "name": "Bob", "trust": WARNING, "hosts_node": False, "delivery": PROPAGATED, "identify": False, "sort_rank": 5, "notes": ""},
            {"hash_hex": hash3.hex(), "name": None, "trust": UNKNOWN, "hosts_node": False, "delivery": None, "identify": False, "sort_rank": None, "notes": "Relay operator"},
        ],
        "announce_count": 3,
        "announces": [
            {"hash_hex": hash1.hex(), "kind": "node", "data_hex": b"Alice Node".hex()},
            {"hash_hex": hash2.hex(), "kind": "peer", "data_hex": b"Bob".hex()},
            {"hash_hex": hash3.hex(), "kind": "pn", "data_hex": ""},
        ],
    }
    write_file(os.path.join(d_dir, "directory_expected.json"), json.dumps(expected, indent=2))


# ─── Node Fixtures ───────────────────────────────────────────────────────
def generate_node(out):
    n_dir = os.path.join(out, "node")

    hash1 = bytes.fromhex("aabbccdd" * 8)  # 32 bytes identity hash
    hash2 = bytes.fromhex("11223344" * 8)

    # .allowed with single entry
    write_file(os.path.join(n_dir, "allowed_single.txt"),
               hash1.hex() + "\n")

    # .allowed with multiple entries
    write_file(os.path.join(n_dir, "allowed_multiple.txt"),
               hash1.hex() + "\n" + hash2.hex() + "\n")

    # .allowed with comments (invalid lines should be skipped)
    write_file(os.path.join(n_dir, "allowed_with_comments.txt"),
               "# This is a comment\n" + hash1.hex() + "\n\n" + "invalid\n" + hash2.hex() + "\n")

    # PeerSettings CBOR — this is a Rust-format CBOR fixture.
    # Python NomadNet stores peer settings as msgpack with different keys
    # (e.g. "announce_interval" in minutes vs "announce_interval_secs").
    # This fixture tests CBOR roundtrip, not Python interop.
    settings = {
        "display_name": "TestPeer",
        "announce_interval_secs": 600,
        "last_announce": 1700000000.0,
        "node_last_announce": None,
        "node_connects": 42,
        "served_page_requests": 100,
        "served_file_requests": 50,
    }
    write_file(os.path.join(n_dir, "peer_settings.cbor"), cbor_encode(settings))

    expected = {
        "hash1_hex": hash1.hex(),
        "hash2_hex": hash2.hex(),
        "peer_settings": settings,
    }
    write_file(os.path.join(n_dir, "node_expected.json"), json.dumps(expected, indent=2))


def generate_browser(out):
    b_dir = os.path.join(out, "browser")
    cases = [
        "abc123:/page/index.mu",
        "abc123:/page/index.mu`name=Alice|age=30",
        "abc123:/page/index.mu`invalid|name=Bob",
        "abc123:/page/index.mu`empty=|=value|equals=a=b|missing|name=Bob",
        "abc123:/page/index.mu`name=Bob`extra",
    ]
    results = []
    for url in cases:
        components = url.split("`")
        parsed_url = url
        fields = []
        if len(components) == 2:
            parsed_url = components[0]
            for entry in components[1].split("|"):
                if "=" in entry:
                    pair = entry.split("=")
                    if len(pair) == 2:
                        fields.append(["var_" + str(pair[0]), str(pair[1])])
        results.append({"input": url, "url": parsed_url, "fields": fields})
    write_file(os.path.join(b_dir, "browser_url_fields.json"),
               json.dumps(results, indent=2))


# ─── Micron Fixtures ────────────────────────────────────────────────────
def generate_micron(out):
    m_dir = os.path.join(out, "micron")

    micron_doc = """>Heading 1
>>Heading 2
>>>Heading 3
<
This is plain text.
`!bold` and `*italic` and `_underline` normal
`FF0000red text`f `B00ff00green bg`b
`[Click here`https://example.com]
`<20|username`>
`[x checkbox]
`(radio option
-
`t
l|c|r
cell1|cell2|cell3
cell4|cell5|cell6
`t
`=
This is literal mode: `!not bold`
`=
`{https://example.com/partial`field1|field2;30}
#!fg=aaff00
#!bg=000000
#!cache=60
# This is a comment
"""

    write_file(os.path.join(m_dir, "micron_full.mu"), micron_doc)

    # Expected AST structure (simplified for validation)
    expected = {
        "blocks": [
            {"type": "heading", "depth": 1, "text": "Heading 1"},
            {"type": "heading", "depth": 2, "text": "Heading 2"},
            {"type": "heading", "depth": 3, "text": "Heading 3"},
            {"type": "depth_reset"},
            {"type": "text", "segments": [{"text": "This is plain text."}]},
            {"type": "divider", "char": "-"},
            {"type": "text", "has_formatting": True},
            {"type": "table", "rows": 3},
            {"type": "literal", "text": "This is literal mode: `!not bold`"},
            {"type": "partial"},
        ]
    }
    write_file(os.path.join(m_dir, "micron_expected.json"), json.dumps(expected, indent=2))

    anchor_doc = """`:intro
Welcome
> First `!Section`
Before `:target inline
`:target Duplicate ignored
> Café & More
`t
Name | Value
--- | ---
one | 1
two | 2
`t
> After Table
"""
    write_file(os.path.join(m_dir, "micron_anchors.mu"), anchor_doc)
    anchor_expected = {
        "anchors": {
            "intro": 0,
            "first-section": 1,
            "target": 2,
            "caf-more": 4,
            "after-table": 11,
        },
        "header_rows": [1, 4, 11],
    }
    write_file(os.path.join(m_dir, "micron_anchors_expected.json"),
               json.dumps(anchor_expected, indent=2))


# ─── Util Fixtures ───────────────────────────────────────────────────────
def generate_util(out):
    u_dir = os.path.join(out, "util")

    cases = [
        None,
        "",
        "   ",
        "Hello World",
        "Hello\u0301 World\u0301",
        "\U0001f600\U0001f601",
        "cafe\u0301",
        "Lucas Teske",
        "a\u0308o\u0308u\u0308",
        "\u4e2d\u6587",
        "test\u200d\u2640",
        "\u00e9",
        "normal",
        "a" * 100,
        "test\r\ntest",
        "\x00null\x00",
        "Z̵̧a̸̗ḽ̵g̸̡o̴̢",
    ]

    results = []
    for inp in cases:
        san = sanitize_name(inp)
        stripped = strip_modifiers(inp) if inp else inp
        results.append({
            "input": inp,
            "sanitize": san,
            "strip": stripped,
        })

    write_file(os.path.join(u_dir, "util_cases.json"), json.dumps(results, indent=2, ensure_ascii=False))

    controls = [
        "a\x00\x01\x08\x0b\x0c\x0e\x1bb\x1fc",
        "A\x7f\x80\x85\x9fB",
        "a\u200b\u200f\u202a\u202e\u2060\u206f\ufeff\ufff0\ufff8b",
        "a\tb\nc",
        "\x00  café  \x1b",
        "\x00\x7f\x9f",
    ]
    pairs = [(text, strip_control_re.sub('', text).strip()) for text in controls]
    write_file(os.path.join(u_dir, "strip_controls.json"), json.dumps(pairs, indent=2))


# ─── Main ────────────────────────────────────────────────────────────────
def main():
    global NOMADNET_DIR, VENDOR_DIR, UTIL_PATH
    args = parse_args()

    NOMADNET_DIR = os.path.join(os.path.abspath(args.nomadnet_dir), "nomadnet")
    VENDOR_DIR = os.path.join(NOMADNET_DIR, "vendor")
    UTIL_PATH = os.path.join(NOMADNET_DIR, "util.py")

    _init_nomadnet_modules()

    out = args.output_dir
    print(f"Generating fixtures in {os.path.abspath(out)}")

    generate_rrc(out)
    generate_directory(out)
    generate_node(out)
    generate_browser(out)
    generate_micron(out)
    generate_util(out)

    print("Done.")


if __name__ == "__main__":
    main()
