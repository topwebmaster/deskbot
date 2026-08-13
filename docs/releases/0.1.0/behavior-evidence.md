# Behavior evidence

Development-host behavior evidence is now available. Fake provider, security
domain, MCP protocol and GNOME adapter tests pass. The rendered panel navigated
all four screens, switched RU/EN, produced no console errors and had no
horizontal overflow at 1280x800, 820x1180 and 390x844. The first phone run
found a 402px overflow at a 390px viewport; the navigation grid was corrected
and the complete run then passed. Screenshots are available at
`/tmp/deskbot-ui-{desktop,tablet,phone}.png` and remain ephemeral evidence.

On the installed development host, the daemon and GNOME extension were active,
the control socket returned five current `ready` components, the panel launched
as one recoverable settings window, and a second launch reused it. The public
window inventory remained policy-filtered. Real AT-SPI application transport,
semantic actions, a clean target VM and full release acceptance remain pending.
