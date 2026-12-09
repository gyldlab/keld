# GH-1184 questions Q-7 through Q-12

Part of: [index](index.md)
Owns: Section 10 open questions Q-7 through Q-12

## 10. Open questions, blockers & unknowns: Questions Q-7 to Q-12

### Q-7: (`window.keld.invoke` widening):

numeric channels beyond Echo `1` need KEL-142/#508
   grammar; none proposed here.

### Q-8: PROPOSED in r3 (rules widened in r3–r5); becomes the decision with exact-content approval of this spec (§10 B-2):

gating is
   defined as narrowing of what the page can cause or see; the static classifier is
   conservative and flags what it cannot prove (§4.8 rule 2 (a)–(d)); a flagged preload's
   window receives grants only with a developer attestation bound to its digest and the main-code digest that covers every flagged
   site and never widens grants (§4.8 rule 3, AC-19, AC-32). Keld does not review third-party
   attestations; it reviews the mechanism, and separately the T-6 qualification attestation
   (§6 T-6). Applied to the qualification evidence: the pinned draw.io preload has seven
   flagged sites (§4.8 table), including the representation-only `watchFile` branch, and
   qualifies only with an attestation for its digest and main-code digest covering all seven. This is a framework
   mechanism; no application exception exists.

### Q-9: (`keld migrate`):

verb reserved (`verb.rs:75`, KEL-17); T-5 needs KEL-17's owner to
   admit the classifier as the first live slice, on top of GH-497's T-1 and T-2 (§6 T-5).

### Q-10: moved to B-7.

E5 never observed natural late delivery, but its at-risk set was
    empty: that is an untested condition, not evidence.

### Q-11: (page CSP vs document-created script) UNKNOWN:

probe with `script-src 'none'`
    on the AC-1 fixture.

### Q-12: (inbound channel narrowing; #540/#541/#1191):

under route D the page sees every
    Host→renderer post, including `webContents.send` channels the preload never subscribes
    to — in Electron no renderer code receives those. Candidate: Host-side inbound literal
    grants (channels the preload subscribes to with a literal; `*` when it subscribes to a
    page-chosen channel, as draw.io's `registerMsgListener` does), enforced before
    `PostWebMessageAsString`. B-10.3 rules on outbound grants; whether it also bars that candidate's `*`
    is this question's owner's call. Until decided, accepted divergence 4 covers it. Decide before
    T-3.
