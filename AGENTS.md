## Image Processing

When the user provides screenshots or images (including clipboard), use the `zai-mcp-server` tools to process them:

- `extract_text_from_screenshot` — OCR for extracting text from screenshots (code, terminal output, docs, general text)
- `analyze_image` — General-purpose image analysis for any visual content not covered by other tools
- `ui_to_artifact` — Convert UI screenshots into code, prompts, specs, or descriptions
- `diagnose_error_screenshot` — Analyze error messages, stack traces, and exception screenshots
- `understand_technical_diagram` — Interpret architecture diagrams, flowcharts, UML, ER diagrams
- `analyze_data_visualization` — Extract insights from charts, graphs, and dashboards
- `ui_diff_check` — Compare two UI screenshots for visual differences
- `analyze_video` — Analyze video content (MP4, MOV, M4V up to 8MB)

Always prefer the specialized tool over `analyze_image` when applicable. If the user pastes an image from clipboard, save it to a temporary file first, then process it.

Every git commit message must end with the following footer (exactly as shown):

```
 🤖 Generated with Mister Maluco

Co-Authored-By: MisterMal <teskeslab@lucasteske.dev>
```

## Language

Always respond in the same language as the user's message.

## Style

Be concise and action-oriented. Avoid overthinking or excessive internal deliberation. Prefer taking immediate action and asking for clarification only when truly necessary.

## LSP

If an LSP reports an error or warning, fix it immediately before moving on.


## Git Platform Automation

When using `gh` or `tea` CLI to create comments, PRs, issues, or any related interactions, always append "Automated by MisterMal" to the body/comment.

## Linear Automation
When using `linear-server` mcp, always append "Automated by MisterMal" to the body/comment.

<!-- context7 -->
Use Context7 MCP to fetch current documentation whenever the user asks about a library, framework, SDK, API, CLI tool, or cloud service -- even well-known ones like React, Next.js, Prisma, Express, Tailwind, Django, or Spring Boot. This includes API syntax, configuration, version migration, library-specific debugging, setup instructions, and CLI tool usage. Use even when you think you know the answer -- your training data may not reflect recent changes. Prefer this over web search for library docs.

Do not use for: refactoring, writing scripts from scratch, debugging business logic, code review, or general programming concepts.

## Steps

1. Always start with `resolve-library-id` using the library name and the user's question, unless the user provides an exact library ID in `/org/project` format
2. Pick the best match (ID format: `/org/project`) by: exact name match, description relevance, code snippet count, source reputation (High/Medium preferred), and benchmark score (higher is better). If results don't look right, try alternate names or queries (e.g., "next.js" not "nextjs", or rephrase the question). Use version-specific IDs when the user mentions a version
3. `query-docs` with the selected library ID and the user's full question (not single words)
4. Answer using the fetched docs
<!-- context7 -->

## Coding

NO HACKS. The user is EXTREMELY concerted about code quality much more than immediate results. If they ask you to build something and, while doing so, you hit a wall, and realize that the only way to ship the requested feature is to introduce a local hack, workaround, monkey patch, duct tap - STOP IMMEDIATLY. Either fix the underlying flaw that blocked you ina ROBUST, WELL DESIGNED, PRODUCTION READY manner, or be honest that the prompt can't be completed without hacks.

- DO NOT INTRODUCE HACKS IN THE CODE BASE
- DO NOT COMMIT CODE THAT COULD BREAK THINGS LATER
- DO NOT COMMIT PARTIAL SOLUTIONS OR WORKAROUNDS.

The author appreciates honestly and he WILL be glad and thankful if you respond a request with "I couldn't complete your request because the repository lacked support for X". He will be even happier if you go ahead and update the repo to provide necessary support in a well designed and robust way. But he will be VERY ANGRY if, while attempting to implement a feature, you introduce a workaround that will potentially break things latter.

## Python

DONT use `--break-system-packages`. Use a venv.

## Integration Testing

Any new feature that has a corresponding Python NomadNet implementation **must** have an integration test against the Python version. This means:

1. Add fixture generation to `tests/integration/generate_fixtures.py`
2. Run the script to generate fixtures in `tests/fixtures/`
3. Add an interop test in `tests/<module>_interop.rs`
4. The test must load the Python-generated fixture and verify the Rust implementation produces identical results

Run `python3 tests/integration/generate_fixtures.py` to regenerate all fixtures.

The Python NomadNet repo is at `/mnt/ldata/Works/TeskesLab/ShadowLink/NomadNet`.

### Integration Test Structure

```
tests/
├── fixtures/                  # Generated by Python, checked into git
│   ├── rrc/                   # RRC CBOR envelopes, history, registry
│   ├── directory/             # Directory CBOR persistence
│   ├── node/                  # .allowed files, peer settings CBOR
│   ├── micron/                # Micron markup documents
│   └── util/                  # sanitize_name/strip_modifiers JSON cases
├── integration/
│   └── generate_fixtures.py   # Python fixture generator
├── rrc_interop.rs             # RRC protocol interop (18 tests)
├── directory_interop.rs       # Directory persistence interop (8 tests)
├── node_interop.rs            # Node access control interop (11 tests)
├── micron_interop.rs          # Micron parser interop (10 tests)
└── util_interop.rs            # Utility function interop (6 tests)
```

### Key Notes

- The Python Directory uses MessagePack for persistence. Our Rust port uses CBOR. Integration tests only test CBOR format (intentional divergence from Python).
- The Python CBOR library is at `NomadNet/nomadnet/vendor/cbor.py`. The Rust uses `ciborium = "0.2"`. Both produce standard CBOR.
- Some functions have intentional behavioral differences (e.g., Rust returns `None` for empty strings where Python returns `""`). The tests account for these.
