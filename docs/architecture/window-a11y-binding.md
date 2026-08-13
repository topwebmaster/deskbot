# Window to accessibility binding

Input is an already-authorized `WindowRecord` and a bounded candidate set.
Output is an `A11yBinding` tied to provider epoch and opaque handle.

GNOME `a11y-dbus-name` plus `a11y-object-path` is authoritative. A fallback must
verify process identity (including start time/cgroup where available), role,
title, and geometry, and may succeed only for one candidate. Zero candidates is
unsupported or temporarily unavailable. Two equally valid candidates is
`A11Y_MAPPING_AMBIGUOUS`. No action is attempted in any failure case.

