# Release gates

Release is sequential: exact source SHA, source checks, docs checks, package
build, package inspection, clean install, desktop/MCP/security acceptance, and
separate evidence capture. Any fix produces a new release candidate and repeats
affected plus dependent gates.

