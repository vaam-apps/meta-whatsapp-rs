# Open questions: Authentication (OTP)

Part of [Open questions](../../OPEN_QUESTIONS.md). The other sections are on
the other parts.

## Authentication (OTP)

13. **Issue limit default.** 5 codes per sliding hour per recipient number
    and purpose, within one service scope (the sending `phone_number_id`
    plus `OtpConfig::namespace`, since e40b86f), plus a 30 s cooldown and 5
    attempts per code: ~0.06 %/day brute-force success on 6 digits against
    one scope. Confirm or tune; opting out is explicit.

    **Decided 2026-09-26 (coordinator, owner's delegation):** keep the
    defaults (5 codes per sliding hour per recipient and purpose within
    one scope, a 30 s cooldown, 5 attempts per code): conservative, and
    the brute-force odds above are small. Swappable by `OtpConfig`, where
    opting out stays explicit. No code.

14. **Pepper custody.** The HMAC pepper (`SecretBytes`) is supplied by the
    integrator; changing it invalidates outstanding codes.

    **Decided 2026-09-26 (coordinator, owner's delegation):** the pepper
    stays the integrator's to hold (a secret manager; the service reads
    `WA_OTP_PEPPER` or its `_FILE`), with no rotation mechanism: codes
    live for minutes, so a rotation only invalidates the codes in flight.
    Swappable: the pepper is an input. No code.
