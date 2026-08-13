---
id: ADR-0009
status: accepted
date: 2026-08-13
---
# Killable AT-SPI workers

Untrusted application accessibility calls run behind process isolation so a
hung provider can be killed without terminating or permanently blocking the
daemon. Circuit breakers are scoped per application.

