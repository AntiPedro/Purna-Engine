# Editor extension protocol v0 (proposal, not implemented)

A local manifest declares `id`, protocol `0`, an entry path relative to its directory, command IDs, and a subset of `selection.read`, `scene.read`, `scene.patch`. Reject duplicate IDs, unsupported versions, symlinks escaping the plugin root and unknown capabilities before loading. A project cannot silently authorize plugins.

Run each extension in a separate limited Luau VM. No native library loading, arbitrary module paths, OS, network, process or credential access. Enforce memory, instruction, message size and wall-time budgets. Host checks capabilities on every call, not only at registration.

| Call | Result |
|---|---|
| `activate(host)` | register declared commands; return disposable handles |
| `host.selection()` | immutable opaque IDs and scene revision |
| `host.read(ids, keys)` | snapshot of allowed properties, no mutable engine references |
| `host.apply(revision, label, edits)` | new revision or typed error; one undo record |
| `deactivate()` | host removes handles, cancels callbacks and destroys VM even on error |

For each apply, validate revision, object lifetime, locks, types, hierarchy and quotas before atomic publication. Reject changes during Play. On any error discard the entire batch. Queue notifications after commit to prevent reentrancy. Tests must cover denial, stale handles, partial failure, undo/redo, unloading and timeout.
