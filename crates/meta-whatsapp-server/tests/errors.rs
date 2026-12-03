//! Acceptance test M1.5: every `ErrorKind` (iterating `ErrorKind::ALL`,
//! library change L1) maps to a documented code and status, and Meta's
//! error text reaches no response.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test crate: a panic is the report

mod common;

use std::collections::{BTreeSet, HashMap};

use common::{Call, Harness, Sample, sample_call, spec_operations};
use meta_whatsapp_rs::ErrorKind;
use meta_whatsapp_rs::core::error::ValidationError;
use meta_whatsapp_rs::webhooks::axum::http::{Method, StatusCode};
use meta_whatsapp_server::error::{CODES, code_info, kind_code};
use meta_whatsapp_server::model::Scope;
use meta_whatsapp_server_core::error::ServiceError;
use serde_json::{Value, json};

/// docs/guides/server/error-model.md, section 5.2, read from the page itself:
/// every code of its table and the status of its row. Parenthesized
/// remarks are not codes; a row of several statuses (`404, 410, 413`)
/// gives each its `;`-separated group of codes.
fn design() -> HashMap<String, u16> {
    let doc = include_str!("../../../docs/guides/server/error-model.md");
    let section = doc
        .split("### 5.2 Codes and statuses")
        .nth(1)
        .and_then(|rest| rest.split("\n### ").next())
        .expect("section 5.2 of docs/guides/server/error-model.md");
    let mut map = HashMap::new();
    let rows = section
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| HTTP") && !l.starts_with("| ---"));
    for row in rows {
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let statuses: Vec<u16> = cells[1]
            .split(',')
            .map(|s| s.trim().parse().unwrap())
            .collect();
        let mut codes_cell = String::new();
        let mut depth = 0;
        for c in cells[2].chars() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ if depth == 0 => codes_cell.push(c),
                _ => {}
            }
        }
        let groups: Vec<&str> = codes_cell.split(';').collect();
        assert!(
            statuses.len() == 1 || statuses.len() == groups.len(),
            "5.2: {row}"
        );
        for (i, group) in groups.iter().enumerate() {
            let status = statuses[if statuses.len() == 1 { 0 } else { i }];
            for code in group.split('`').skip(1).step_by(2) {
                assert!(
                    map.insert(code.to_owned(), status).is_none(),
                    "{code} twice in 5.2"
                );
            }
        }
    }
    assert!(map.len() >= 60, "{} codes read from 5.2", map.len());
    map
}

/// The service's table is the design's, code for code and status for
/// status.
#[test]
fn the_codes_are_the_designs() {
    let design = design();
    assert_eq!(
        CODES.len(),
        design.len(),
        "codes the design does not list, or missing ones"
    );
    for (code, status, _) in CODES {
        assert_eq!(design.get(*code), Some(status), "{code}");
    }
}

/// M1.5, first half. Decisive: a kind a new library release adds (it
/// appears in `ErrorKind::ALL`) and the service does not map.
#[test]
fn every_error_kind_maps_to_a_documented_code_and_status() {
    let design = design();
    assert!(ErrorKind::ALL.len() >= 40);
    for kind in ErrorKind::ALL {
        let code = kind_code(*kind);
        let status = design
            .get(code)
            .unwrap_or_else(|| panic!("{kind:?} maps to `{code}`, which the design does not list"));
        let (answered, _) = code_info(code).unwrap();
        assert_eq!(answered.as_u16(), *status, "{kind:?}");
        // The code is the kind's L1 name, but for the one the design renames.
        if *kind == ErrorKind::Authentication {
            assert_eq!(code, "reconnect_required");
        } else {
            assert_eq!(code, kind.as_str());
        }
    }
}

/// A Graph code of each kind (from `ErrorKind::from_code`'s documentation);
/// the test fails for a kind that has none here.
const REPRESENTATIVE: &[(ErrorKind, i64)] = &[
    (ErrorKind::Authentication, 190),
    (ErrorKind::Permission, 200),
    (ErrorKind::RateLimited, 130429),
    (ErrorKind::SpamRateLimited, 131048),
    (ErrorKind::PairRateLimited, 131056),
    (ErrorKind::ClassificationLimitReached, 131064),
    (ErrorKind::AccountRestricted, 368),
    (ErrorKind::CountryRestricted, 130497),
    (ErrorKind::InvalidParameter, 100),
    (ErrorKind::UnsupportedMessageType, 131051),
    (ErrorKind::CustomerServiceWindowClosed, 131047),
    (ErrorKind::ThreadOwnedElsewhere, 131070),
    (ErrorKind::EcosystemEngagementLimit, 131049),
    (ErrorKind::MarketingOptedOut, 131050),
    (ErrorKind::MarketingNotAllowed, 131055),
    (ErrorKind::Undeliverable, 131026),
    (ErrorKind::BlockedByBusiness, 130403),
    (ErrorKind::ExperimentHoldout, 130472),
    (ErrorKind::RecipientNotSupported, 131062),
    (ErrorKind::MediaDownloadFailed, 131052),
    (ErrorKind::MediaUploadFailed, 131053),
    (ErrorKind::TemplateParameterMismatch, 132000),
    (ErrorKind::TemplateNotFound, 132001),
    (ErrorKind::TemplateTextTooLong, 132005),
    (ErrorKind::TemplatePolicyViolation, 132007),
    (ErrorKind::TemplatePaused, 132015),
    (ErrorKind::TemplateDisabled, 132016),
    (ErrorKind::TemplateSyncing, 134101),
    (ErrorKind::TemplateUnavailable, 134102),
    (ErrorKind::SampleTemplateNotAllowed, 131058),
    (ErrorKind::TemplateLimitReached, 2388019),
    (ErrorKind::TemplateRejected, 2388039),
    (ErrorKind::FlowUnavailable, 132068),
    (ErrorKind::Registration, 133010),
    (ErrorKind::TwoStepVerification, 133005),
    (ErrorKind::SyncNotAllowed, 2593107),
    (ErrorKind::DuplicateOnboarding, 1752041),
    (ErrorKind::NotFound, 2494164),
    (ErrorKind::FeatureNotAvailable, 2494165),
    (ErrorKind::InvalidCursor, 131059),
    (ErrorKind::GroupPartiallyApplied, 131201),
    (ErrorKind::RecipientTermsNotAccepted, 131203),
    (ErrorKind::GroupLimitReached, 131204),
    (ErrorKind::GroupSuspended, 131207),
    (ErrorKind::GroupRateLimited, 131208),
    (ErrorKind::GroupParticipantNotFound, 131212),
    (ErrorKind::JoinRequestNotFound, 131213),
    (ErrorKind::GroupCreationDisabled, 131214),
    (ErrorKind::CallingNotEnabled, 138000),
    (ErrorKind::CallingTemporarilyDisabled, 138014),
    (ErrorKind::CallPermissionMissing, 138006),
    (ErrorKind::CallPermissionAlreadyGranted, 138017),
    (ErrorKind::CallAlreadyOngoing, 138003),
    (ErrorKind::CallLimitReached, 138002),
    (ErrorKind::CallConnectionFailed, 138004),
    (ErrorKind::CallMediaTimeout, 138021),
    (ErrorKind::Payment, 131042),
    (ErrorKind::ServiceUnavailable, 131000),
    (ErrorKind::Unknown, 999999999),
];

/// The kinds no Graph code maps to yet, each with the library's local
/// refusal of that kind (raised before any request). A kind leaves this
/// list for [`REPRESENTATIVE`] when Meta documents a code for it, as
/// `ThreadOwnedElsewhere` did (`131070`); none is left today.
fn local_only() -> Vec<(ErrorKind, meta_whatsapp_rs::Error)> {
    Vec::new()
}

/// The library's local refusals of a state Meta refuses too, with a Graph
/// code of their kind (in [`REPRESENTATIVE`]): the inbox's closed window
/// (Meta's `131047`) and its thread another app owns (Meta's `131070`).
fn local_refusals() -> Vec<(ErrorKind, meta_whatsapp_rs::Error)> {
    vec![
        (
            ErrorKind::CustomerServiceWindowClosed,
            ValidationError::customer_service_window_closed().into(),
        ),
        (
            ErrorKind::ThreadOwnedElsewhere,
            ValidationError::thread_owned_elsewhere().into(),
        ),
    ]
}

/// Every Graph code `ErrorKind::from_code` names is below this (the
/// highest is `2593109` today); a code above it would escape the scan in
/// [`a_local_refusal_answers_its_kinds_code_and_status`].
const GRAPH_CODES_BELOW: i64 = 10_000_000;

/// A kind the library raises locally answers its own code and status, not
/// `invalid_request`: the inbox's ownership refusal is a state to change
/// (`409`), like the window's, and answers what Meta's code of the same
/// kind does. Decisive: either classify arm; and a Graph code mapped to a
/// kind still listed in `local_only` (its Graph path would go untested end
/// to end).
#[test]
fn a_local_refusal_answers_its_kinds_code_and_status() {
    let design = design();
    assert!(
        REPRESENTATIVE
            .iter()
            .all(|(k, c)| *k == ErrorKind::Unknown || *c < GRAPH_CODES_BELOW),
        "raise GRAPH_CODES_BELOW"
    );
    let local: Vec<ErrorKind> = local_only().into_iter().map(|(k, _)| k).collect();
    if let Some(code) = (0..GRAPH_CODES_BELOW).find(|c| local.contains(&ErrorKind::from_code(*c))) {
        panic!(
            "Graph code {code} maps to {:?}: move the kind from local_only to REPRESENTATIVE",
            ErrorKind::from_code(code)
        );
    }
    for (kind, _) in local_only() {
        assert!(
            REPRESENTATIVE.iter().all(|(k, _)| *k != kind),
            "{kind:?} has a Graph code: list it in REPRESENTATIVE instead"
        );
    }
    for (kind, _) in local_refusals() {
        assert!(
            REPRESENTATIVE.iter().any(|(k, _)| *k == kind),
            "{kind:?} has no Graph code: list it in local_only instead"
        );
    }
    for (kind, error) in local_only().into_iter().chain(local_refusals()) {
        assert_eq!(error.kind(), kind, "{error}");
        let answered = ServiceError::from_library(&error);
        assert_eq!(answered.code(), kind_code(kind), "{kind:?}");
        assert_eq!(Some(&answered.status()), design.get(kind_code(kind)));
        assert_eq!(answered.field(), None, "{kind:?}");
        assert!(!answered.may_have_been_sent() && !answered.is_retryable());
        // Through a step too.
        let step = ServiceError::from_library(&error.in_step("reply"));
        assert_eq!((step.code(), step.step()), (kind_code(kind), Some("reply")));
    }
    assert_eq!(
        code_info("thread_owned_elsewhere").unwrap().0,
        StatusCode::CONFLICT
    );
}

const TENANT: &str = "merchant-42";
const WABA: &str = "102290129340398";
const PN: &str = "106540352242922";
const SENTINEL: &str = "SENTINEL-7f3a91";

/// A Graph error whose every text carries the sentinel.
fn graph_error(code: i64) -> Value {
    json!({"error": {
        "message": format!("({code}) {SENTINEL} message"),
        "title": format!("{SENTINEL} title"),
        "type": "OAuthException",
        "code": code,
        "error_user_title": format!("{SENTINEL} user title"),
        "error_user_msg": format!("{SENTINEL} user message"),
        "fbtrace_id": "AXsgnV2Cm3ZMGF3dF_cfYIn"
    }})
}

/// M1.5, second half, end to end: each kind of Graph error, on a number
/// route, answers its code and status, `graph.code`, and none of Meta's
/// texts.
#[tokio::test]
async fn each_kind_answers_its_code_and_no_meta_text() {
    let covered: Vec<ErrorKind> = REPRESENTATIVE.iter().map(|(k, _)| *k).collect();
    let local: Vec<ErrorKind> = local_only().into_iter().map(|(k, _)| k).collect();
    for kind in ErrorKind::ALL {
        assert!(
            covered.contains(kind) || local.contains(kind),
            "{kind:?} has no representative code here, nor a local error"
        );
    }
    for (kind, code) in REPRESENTATIVE {
        assert_eq!(ErrorKind::from_code(*code), *kind, "{code}");
        let h = Harness::new();
        h.tenant(TENANT).await;
        h.connect(TENANT, WABA, &[PN], "TOKEN").await;
        let key = h.tenant_key(TENANT, &[Scope::Numbers]).await;
        h.graph.push_json(400, graph_error(*code));
        let reply = h
            .call(Call::get(format!("/v1/numbers/{PN}")).key(&key))
            .await;
        let expected = kind_code(*kind);
        assert_eq!(reply.code(), expected, "{kind:?}");
        assert_eq!(reply.status, code_info(expected).unwrap().0, "{kind:?}");
        let body = reply.json();
        assert_eq!(body["error"]["graph"]["code"], *code);
        assert_eq!(
            body["error"]["graph"]["fbtrace_id"],
            "AXsgnV2Cm3ZMGF3dF_cfYIn"
        );
        // A 4xx Graph error proves Meta did nothing.
        assert_eq!(body["error"]["may_have_been_sent"], false, "{kind:?}");
        assert!(
            body["error"]["request_id"]
                .as_str()
                .unwrap()
                .starts_with("req_")
        );
        assert!(!reply.text.contains(SENTINEL), "{kind:?}: {}", reply.text);
        assert_eq!(h.graph.remaining(), 0);
    }
}

/// The Graph API's Business Use Case limits (`80008` WhatsApp Business
/// Management API, `80009` Catalog Management, `80014` Catalog Batch) are
/// Meta's throttling: `429 rate_limited`, retryable, nothing done. Before
/// the library mapped them they were `502 unknown`, not retryable. The
/// service does not know Meta's wait (the library does not read
/// `X-Business-Use-Case-Usage`), so there is no `Retry-After`. The same
/// table's codes for APIs the library does not call stay `unknown`.
/// Decisive: a code dropped from `ErrorKind::from_code`.
#[tokio::test]
async fn a_business_use_case_limit_is_rate_limited() {
    for (code, expected, status, retryable) in [
        (80_008, "rate_limited", 429, true),
        (80_009, "rate_limited", 429, true),
        (80_014, "rate_limited", 429, true),
        (80_004, "unknown", 502, false),
    ] {
        let h = Harness::new();
        h.tenant(TENANT).await;
        h.connect(TENANT, WABA, &[PN], "TOKEN").await;
        let key = h.tenant_key(TENANT, &[Scope::Numbers]).await;
        h.graph.push_json(400, graph_error(code));
        let reply = h
            .call(Call::get(format!("/v1/numbers/{PN}")).key(&key))
            .await;
        assert_eq!(reply.code(), expected, "{code}");
        assert_eq!(reply.status.as_u16(), status, "{code}");
        let body = reply.json();
        assert_eq!(body["error"]["retryable"], retryable, "{code}");
        assert_eq!(body["error"]["may_have_been_sent"], false, "{code}");
        assert_eq!(body["error"]["graph"]["code"], code);
        assert!(reply.headers.get("retry-after").is_none(), "{code}");
        assert!(!reply.text.contains(SENTINEL), "{code}: {}", reply.text);
        assert_eq!(h.graph.remaining(), 0);
    }
}

/// The operations of the committed document that ask Meta something when
/// called with `common::sample_call`. The test below finds them by calling
/// every operation, and fails when they differ from this list: a new route
/// is looked at before it passes.
const CALLS_META: &[&str] = &[
    "GET /v1/numbers/{pn}",
    "GET /v1/numbers/{pn}/profile",
    "PATCH /v1/numbers/{pn}/profile",
    "DELETE /v1/wabas/{waba_id}",
    "POST /v1/admin/tenants/{id}/wabas",
    // Roadmap M5h2: the agreement's state read signs nothing, so it is not
    // gated and meets Meta (D430).
    "POST /v1/admin/businesses/{business_id}/max-price-agreement/state",
    "DELETE /v1/admin/tenants/{id}",
    "DELETE /v1/admin/wabas/{waba_id}/binding",
    "POST /v1/numbers/{pn}/messages",
    "POST /v1/numbers/{pn}/messages/{message_id}/read",
    "POST /v1/numbers/{pn}/media",
    "GET /v1/numbers/{pn}/media/{media_id}",
    "DELETE /v1/numbers/{pn}/media/{media_id}",
    "GET /v1/wabas/{waba_id}/templates",
    "POST /v1/wabas/{waba_id}/templates",
    "DELETE /v1/wabas/{waba_id}/templates",
    "GET /v1/wabas/{waba_id}/templates/{id}",
    "POST /v1/numbers/{pn}/conversations/{contact}/messages",
    "POST /v1/wabas/{waba_id}/templates/authentication",
    // Roadmap M3d: none of them in `DETAILS_KEPT` (Meta's texts could
    // quote the PIN or the code).
    "POST /v1/numbers/{pn}/request-code",
    "POST /v1/numbers/{pn}/verify-code",
    "POST /v1/numbers/{pn}/register",
    "POST /v1/numbers/{pn}/deregister",
    "POST /v1/numbers/{pn}/two-step-pin",
    "GET /v1/wabas/{waba_id}/payment-configurations",
    "POST /v1/wabas/{waba_id}/payment-configurations",
    "GET /v1/wabas/{waba_id}/payment-configurations/{configuration_name}",
    "DELETE /v1/wabas/{waba_id}/payment-configurations/{configuration_name}",
    "POST /v1/wabas/{waba_id}/payment-configurations/{configuration_name}/oauth-link",
    "GET /v1/numbers/{pn}/payments/{configuration_name}/{reference_id}",
    "POST /v1/numbers/{pn}/payments/refunds",
    // Roadmap M5c2: the display name's request and status.
    "POST /v1/numbers/{pn}/display-name",
    "GET /v1/numbers/{pn}/display-name",
    // Roadmap M5c3: the settings routes that are not the legal act (that,
    // `PUT …/compliance-info`, is off in this harness and asks Meta
    // nothing: tests/number_settings.rs runs it with the sentinel).
    "POST /v1/numbers/{pn}/official-business-account",
    "DELETE /v1/numbers/{pn}/contact-book/{bsuid}",
    "GET /v1/numbers/{pn}/settings",
    "PATCH /v1/numbers/{pn}/settings",
    "PUT /v1/numbers/{pn}/settings/payload-encryption",
    "DELETE /v1/numbers/{pn}/settings/payload-encryption",
    "GET /v1/numbers/{pn}/username",
    "PUT /v1/numbers/{pn}/username",
    "DELETE /v1/numbers/{pn}/username",
    "GET /v1/numbers/{pn}/username/suggestions",
    "GET /v1/numbers/{pn}/official-business-account",
    "GET /v1/numbers/{pn}/compliance-info",
    "GET /v1/numbers/{pn}/health-status",
    "GET /v1/numbers/{pn}/conversational-components",
    "PUT /v1/numbers/{pn}/conversational-components",
    // Roadmap M5d2: a number's business public key (a public key: Meta's
    // `details` are kept). The Flow media download asks the CDN, never
    // Meta's API.
    "GET /v1/numbers/{pn}/business-public-key",
    "PUT /v1/numbers/{pn}/business-public-key",
    // Roadmap M5c6: the WABA's health and the override's read and clear
    // (the set is off in this harness and asks Meta nothing:
    // tests/webhook_override.rs runs it).
    "GET /v1/wabas/{waba_id}/health-status",
    "GET /v1/numbers/{pn}/webhook-override",
    "DELETE /v1/numbers/{pn}/webhook-override",
    // Roadmap M5f: the group routes, on a group the number holds.
    "POST /v1/numbers/{pn}/groups",
    "GET /v1/numbers/{pn}/groups",
    "GET /v1/numbers/{pn}/groups/{group_id}",
    "PATCH /v1/numbers/{pn}/groups/{group_id}",
    "PUT /v1/numbers/{pn}/groups/{group_id}/picture",
    "DELETE /v1/numbers/{pn}/groups/{group_id}",
    "GET /v1/numbers/{pn}/groups/{group_id}/invite-link",
    "POST /v1/numbers/{pn}/groups/{group_id}/invite-link",
    "GET /v1/numbers/{pn}/groups/{group_id}/participants",
    "POST /v1/numbers/{pn}/groups/{group_id}/participants/remove",
    "GET /v1/numbers/{pn}/groups/{group_id}/join-requests",
    "POST /v1/numbers/{pn}/groups/{group_id}/join-requests/approve",
    "POST /v1/numbers/{pn}/groups/{group_id}/join-requests/reject",
    "GET /v1/numbers/{pn}/groups/{group_id}/analytics",
    // Roadmap M5e: the calling routes, on a call the number holds.
    "GET /v1/numbers/{pn}/call-settings",
    "PATCH /v1/numbers/{pn}/call-settings",
    "GET /v1/numbers/{pn}/call-permissions",
    "POST /v1/numbers/{pn}/call-settings/voicemail-announcement",
    "POST /v1/numbers/{pn}/calls",
    "POST /v1/numbers/{pn}/calls/{call_id}/pre-accept",
    "POST /v1/numbers/{pn}/calls/{call_id}/accept",
    "POST /v1/numbers/{pn}/calls/{call_id}/reject",
    "POST /v1/numbers/{pn}/calls/{call_id}/terminate",
    "GET /v1/wabas/{waba_id}/analytics/calls",
    // Roadmap M5b.
    "PATCH /v1/wabas/{waba_id}/templates/{id}",
    "POST /v1/wabas/{waba_id}/templates/{id}/unpause",
    "GET /v1/wabas/{waba_id}/templates/{id}/compare",
    "POST /v1/wabas/{waba_id}/templates/archive",
    "POST /v1/wabas/{waba_id}/templates/unarchive",
    "GET /v1/wabas/{waba_id}/templates/library",
    "POST /v1/wabas/{waba_id}/templates/library",
    "POST /v1/wabas/{waba_id}/templates/migrations",
    "POST /v1/wabas/{waba_id}/template-groups",
    "GET /v1/wabas/{waba_id}/template-groups/{group_id}",
    "PATCH /v1/wabas/{waba_id}/template-groups/{group_id}",
    "DELETE /v1/wabas/{waba_id}/template-groups/{group_id}",
    // Roadmap M5d.
    "POST /v1/wabas/{waba_id}/flows",
    "GET /v1/wabas/{waba_id}/flows",
    "GET /v1/wabas/{waba_id}/flows/{flow_id}",
    "PATCH /v1/wabas/{waba_id}/flows/{flow_id}",
    "PUT /v1/wabas/{waba_id}/flows/{flow_id}/json",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/preview",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/publish",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/deprecate",
    "DELETE /v1/wabas/{waba_id}/flows/{flow_id}",
    // Roadmap M5g.
    "GET /v1/numbers/{pn}/commerce-settings",
    "PATCH /v1/numbers/{pn}/commerce-settings",
    "GET /v1/wabas/{waba_id}/catalogs",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/products",
    "POST /v1/numbers/{pn}/qr-codes",
    "GET /v1/numbers/{pn}/qr-codes",
    "GET /v1/numbers/{pn}/qr-codes/{code}",
    "PATCH /v1/numbers/{pn}/qr-codes/{code}",
    "DELETE /v1/numbers/{pn}/qr-codes/{code}",
    "GET /v1/wabas/{waba_id}/analytics/messaging",
    "GET /v1/wabas/{waba_id}/analytics/conversations",
    "GET /v1/wabas/{waba_id}/analytics/pricing",
    "GET /v1/wabas/{waba_id}/analytics/templates",
    // Roadmap M5g2.
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/product-sets",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/product-sets/{set_id}",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/products/{product_id}",
    "GET /v1/wabas/{waba_id}/analytics/template-groups",
    // (The insights are a legal act, off in this harness: Meta is not asked.)
    "PUT /v1/wabas/{waba_id}/analytics/templates/{template_id}/click-tracking",
    "GET /v1/numbers/{pn}/blocked-users",
    "POST /v1/numbers/{pn}/blocked-users",
    "POST /v1/numbers/{pn}/blocked-users/unblock",
    // Roadmap M5h: marketing sends, max price and welcome message sequences.
    "POST /v1/numbers/{pn}/marketing-messages",
    "GET /v1/wabas/{waba_id}/marketing/onboarding",
    "GET /v1/wabas/{waba_id}/marketing/cloud-api-marketing",
    "PUT /v1/wabas/{waba_id}/marketing/cloud-api-marketing",
    "POST /v1/wabas/{waba_id}/marketing/template-duplicates",
    "GET /v1/wabas/{waba_id}/marketing/reach-estimates",
    "GET /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "PUT /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "DELETE /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "POST /v1/wabas/{waba_id}/welcome-sequences",
    "GET /v1/wabas/{waba_id}/welcome-sequences",
    "GET /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    "PATCH /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    "DELETE /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    // Roadmap M5l: the three actions are not in `DETAILS_KEPT` (Meta's
    // texts may quote the user, D221).
    "GET /v1/numbers/{pn}/routing-roles",
    "POST /v1/numbers/{pn}/thread-control/pass",
    "POST /v1/numbers/{pn}/thread-control/take",
    "POST /v1/numbers/{pn}/thread-control/release",
    // Roadmap M5j: the reads of a tenant's WABA (the legal acts are off in
    // this harness and the billing migration unknown, so the rest ask
    // nothing; the operator's have no partner business here).
    "GET /v1/wabas/{waba_id}/business-verification",
    "GET /v1/wabas/{waba_id}/solution-migration-intents/{intent_id}",
];

/// Operations whose call to Meta is best effort: whatever Meta answers,
/// they succeed without a body.
const BEST_EFFORT: &[&str] = &["DELETE /v1/admin/wabas/{waba_id}/binding"];

/// Operations that answer Meta's `error_data.details` (section 5.1: every
/// route but OTP and signup; opt-in per route, so a route missing here
/// must answer without it).
const DETAILS_KEPT: &[&str] = &[
    "GET /v1/numbers/{pn}",
    "GET /v1/numbers/{pn}/profile",
    "PATCH /v1/numbers/{pn}/profile",
    "DELETE /v1/wabas/{waba_id}",
    "POST /v1/admin/tenants/{id}/wabas",
    "DELETE /v1/admin/tenants/{id}",
    "POST /v1/numbers/{pn}/messages",
    "POST /v1/numbers/{pn}/messages/{message_id}/read",
    "POST /v1/numbers/{pn}/media",
    "GET /v1/numbers/{pn}/media/{media_id}",
    "DELETE /v1/numbers/{pn}/media/{media_id}",
    "GET /v1/wabas/{waba_id}/templates",
    "POST /v1/wabas/{waba_id}/templates",
    "DELETE /v1/wabas/{waba_id}/templates",
    "GET /v1/wabas/{waba_id}/templates/{id}",
    "POST /v1/numbers/{pn}/conversations/{contact}/messages",
    "POST /v1/wabas/{waba_id}/templates/authentication",
    "GET /v1/wabas/{waba_id}/payment-configurations",
    "POST /v1/wabas/{waba_id}/payment-configurations",
    "GET /v1/wabas/{waba_id}/payment-configurations/{configuration_name}",
    "DELETE /v1/wabas/{waba_id}/payment-configurations/{configuration_name}",
    "POST /v1/wabas/{waba_id}/payment-configurations/{configuration_name}/oauth-link",
    "GET /v1/numbers/{pn}/payments/{configuration_name}/{reference_id}",
    "POST /v1/numbers/{pn}/payments/refunds",
    // Roadmap M5c2.
    "POST /v1/numbers/{pn}/display-name",
    "GET /v1/numbers/{pn}/display-name",
    // Roadmap M5c3: not the payload encryption calls and the settings
    // read, whose answers may carry key material (their Meta texts are
    // withheld).
    "PATCH /v1/numbers/{pn}/settings",
    "GET /v1/numbers/{pn}/username",
    "PUT /v1/numbers/{pn}/username",
    "DELETE /v1/numbers/{pn}/username",
    "GET /v1/numbers/{pn}/username/suggestions",
    "GET /v1/numbers/{pn}/official-business-account",
    "POST /v1/numbers/{pn}/official-business-account",
    "GET /v1/numbers/{pn}/compliance-info",
    "GET /v1/numbers/{pn}/health-status",
    "GET /v1/numbers/{pn}/conversational-components",
    "PUT /v1/numbers/{pn}/conversational-components",
    "GET /v1/numbers/{pn}/business-public-key",
    "PUT /v1/numbers/{pn}/business-public-key",
    "DELETE /v1/numbers/{pn}/contact-book/{bsuid}",
    // Roadmap M5c6.
    "GET /v1/wabas/{waba_id}/health-status",
    "GET /v1/numbers/{pn}/webhook-override",
    "DELETE /v1/numbers/{pn}/webhook-override",
    // Roadmap M5b.
    "PATCH /v1/wabas/{waba_id}/templates/{id}",
    "POST /v1/wabas/{waba_id}/templates/{id}/unpause",
    "GET /v1/wabas/{waba_id}/templates/{id}/compare",
    "POST /v1/wabas/{waba_id}/templates/archive",
    "POST /v1/wabas/{waba_id}/templates/unarchive",
    "GET /v1/wabas/{waba_id}/templates/library",
    "POST /v1/wabas/{waba_id}/templates/library",
    "POST /v1/wabas/{waba_id}/templates/migrations",
    "POST /v1/wabas/{waba_id}/template-groups",
    "GET /v1/wabas/{waba_id}/template-groups/{group_id}",
    "PATCH /v1/wabas/{waba_id}/template-groups/{group_id}",
    "DELETE /v1/wabas/{waba_id}/template-groups/{group_id}",
    // Roadmap M5d.
    "POST /v1/wabas/{waba_id}/flows",
    "GET /v1/wabas/{waba_id}/flows",
    "GET /v1/wabas/{waba_id}/flows/{flow_id}",
    "PATCH /v1/wabas/{waba_id}/flows/{flow_id}",
    "PUT /v1/wabas/{waba_id}/flows/{flow_id}/json",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/preview",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/publish",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/deprecate",
    "DELETE /v1/wabas/{waba_id}/flows/{flow_id}",
    // Roadmap M5g: not the QR codes that carry a message (create, change)
    // and not the block list's, whose Meta texts may quote it (D143).
    "GET /v1/numbers/{pn}/commerce-settings",
    "PATCH /v1/numbers/{pn}/commerce-settings",
    "GET /v1/wabas/{waba_id}/catalogs",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/products",
    "GET /v1/numbers/{pn}/qr-codes",
    "GET /v1/numbers/{pn}/qr-codes/{code}",
    "DELETE /v1/numbers/{pn}/qr-codes/{code}",
    "GET /v1/wabas/{waba_id}/analytics/messaging",
    "GET /v1/wabas/{waba_id}/analytics/conversations",
    "GET /v1/wabas/{waba_id}/analytics/pricing",
    "GET /v1/wabas/{waba_id}/analytics/templates",
    // Roadmap M5g2: the reads; the two switches answer no text of Meta's.
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/product-sets",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/product-sets/{set_id}",
    "GET /v1/wabas/{waba_id}/analytics/template-groups",
    "GET /v1/wabas/{waba_id}/catalogs/{catalog_id}/products/{product_id}",
    // Roadmap M5l: the roles read names no user.
    "GET /v1/numbers/{pn}/routing-roles",
    // Roadmap M5e: the call analytics keep Meta's details as the other
    // analytics do; the calling routes of a number do not (an SDP line
    // may be quoted by a refusal).
    "GET /v1/wabas/{waba_id}/analytics/calls",
    // Roadmap M5j: opt in with `with_details`.
    "GET /v1/wabas/{waba_id}/business-verification",
    "GET /v1/wabas/{waba_id}/solution-migration-intents/{intent_id}",
    // Roadmap M5h: not a send and not a sequence's creation (Meta's texts may quote a parameter or the welcome message).
    "GET /v1/wabas/{waba_id}/marketing/onboarding",
    "GET /v1/wabas/{waba_id}/marketing/cloud-api-marketing",
    "PUT /v1/wabas/{waba_id}/marketing/cloud-api-marketing",
    "POST /v1/wabas/{waba_id}/marketing/template-duplicates",
    "GET /v1/wabas/{waba_id}/marketing/reach-estimates",
    "GET /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "PUT /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "DELETE /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "GET /v1/wabas/{waba_id}/welcome-sequences",
    "GET /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    "PATCH /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    "DELETE /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
];

/// Operations on an object named by id (a media id, a template id): Meta
/// refusing the object (a 4xx such as `100`) is `404 not_found`, without
/// Meta's code or `details`, like an object that does not exist (another
/// tenant's must look like a missing one: tests/authz.rs).
const OBJECT_BY_ID: &[&str] = &[
    "GET /v1/numbers/{pn}/media/{media_id}",
    "DELETE /v1/numbers/{pn}/media/{media_id}",
    "GET /v1/wabas/{waba_id}/templates/{id}",
    // Roadmap M5b: a template id looked for by its name first, a group
    // read for its WABA first.
    "PATCH /v1/wabas/{waba_id}/templates/{id}",
    "POST /v1/wabas/{waba_id}/templates/{id}/unpause",
    "GET /v1/wabas/{waba_id}/templates/{id}/compare",
    "GET /v1/wabas/{waba_id}/template-groups/{group_id}",
    "PATCH /v1/wabas/{waba_id}/template-groups/{group_id}",
    "DELETE /v1/wabas/{waba_id}/template-groups/{group_id}",
    // Roadmap M5d: a Flow id read for its WABA first (the one request an
    // id Meta refuses is `404` on).
    "GET /v1/wabas/{waba_id}/flows/{flow_id}",
    "PATCH /v1/wabas/{waba_id}/flows/{flow_id}",
    "PUT /v1/wabas/{waba_id}/flows/{flow_id}/json",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/preview",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/publish",
    "POST /v1/wabas/{waba_id}/flows/{flow_id}/deprecate",
    "DELETE /v1/wabas/{waba_id}/flows/{flow_id}",
    // A configuration named by its name (roadmap P2): in its WABA's path,
    // or looked for there before a lookup or a refund.
    "GET /v1/wabas/{waba_id}/payment-configurations/{configuration_name}",
    "GET /v1/numbers/{pn}/payments/{configuration_name}/{reference_id}",
    "POST /v1/numbers/{pn}/payments/refunds",
    // Roadmap M5f: a group Meta no longer has.
    "GET /v1/numbers/{pn}/groups/{group_id}",
    "DELETE /v1/numbers/{pn}/groups/{group_id}",
    "GET /v1/numbers/{pn}/groups/{group_id}/invite-link",
    "GET /v1/numbers/{pn}/groups/{group_id}/participants",
    "GET /v1/numbers/{pn}/groups/{group_id}/join-requests",
    "GET /v1/numbers/{pn}/groups/{group_id}/analytics",
    // Roadmap M5g2: a group read for its WABA first, for each id.
    "GET /v1/wabas/{waba_id}/analytics/template-groups",
    "PUT /v1/wabas/{waba_id}/analytics/templates/{template_id}/click-tracking",
    // Roadmap M5j: an intent Meta refuses is not this WABA's.
    "GET /v1/wabas/{waba_id}/solution-migration-intents/{intent_id}",
    // Roadmap M5h: a template or a sequence looked for in its WABA first.
    "POST /v1/wabas/{waba_id}/marketing/template-duplicates",
    "GET /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "PUT /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "DELETE /v1/wabas/{waba_id}/marketing/templates/{template_id}/max-price",
    "GET /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    "PATCH /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
    "DELETE /v1/wabas/{waba_id}/welcome-sequences/{sequence_id}",
];

/// Operations whose answer is success for any 2xx Meta sends (the library:
/// "Meta documents no response body; success unless `success: false`":
/// roadmap M5f's group changes), so a `200` that is no JSON is not an error
/// for them: it is `2xx`, and answers no Meta text.
const SUCCESS_ON_ANY_200: &[&str] = &[
    "PATCH /v1/numbers/{pn}/groups/{group_id}",
    "PUT /v1/numbers/{pn}/groups/{group_id}/picture",
    "POST /v1/numbers/{pn}/groups/{group_id}/participants/remove",
];

/// Meta's answers the sentinel test gives every operation: `(status,
/// body, the details a route that keeps them answers, whether it refuses
/// an object named by id)`.
fn sentinel_answers() -> Vec<(u16, String, Option<&'static str>, bool)> {
    let with_data = |code: i64, data: Value| {
        let mut error = graph_error(code);
        error["error"]["error_data"] = data;
        error.to_string()
    };
    vec![
        (400, graph_error(100).to_string(), None, true),
        (
            400,
            with_data(131047, json!({"details": "Meta's own\u{7}\r\n details"})),
            Some("Meta's own details"),
            false,
        ),
        (
            400,
            with_data(100, json!("a string error_data")),
            Some("a string error_data"),
            true,
        ),
        (500, graph_error(131000).to_string(), None, false),
        (
            502,
            format!("<html><body>{SENTINEL} bad gateway</body></html>"),
            None,
            false,
        ),
        (
            200,
            format!("{{\"id\": \"{SENTINEL}\", \"quality_rating\": 7"),
            None,
            false,
        ),
    ]
}

/// M1.5's sentinel, on every operation of the committed document: Meta's
/// error texts, a non-Graph answer and an unreadable one reach no
/// response. Decisive: a Meta text copied into a body, on any route.
#[tokio::test]
async fn a_sentinel_in_metas_answer_reaches_no_response() {
    let answers = sentinel_answers();
    let sample = Sample {
        tenant: TENANT.to_owned(),
        waba: WABA.to_owned(),
        pn: PN.to_owned(),
        key_id: "placeholder".to_owned(),
    };
    let mut calling = BTreeSet::new();
    let mut quiet = BTreeSet::new();
    for operation in spec_operations() {
        for (status, body, details, refuses_object) in &answers {
            let h = Harness::new();
            let admin = h.admin_key().await;
            h.tenant(TENANT).await;
            h.connect(TENANT, WABA, &[PN], "TOKEN").await;
            // The sample's group is the number's (roadmap M5f), as a group
            // route needs it to ask Meta anything.
            let held = h
                .webhook(&common::meta::group_created(
                    WABA,
                    PN,
                    common::SAMPLE_TEMPLATE_GROUP_ID,
                ))
                .await;
            assert_eq!(held.status, StatusCode::OK, "{}", held.text);
            // And the sample's call (roadmap M5e), as a call route needs
            // it to ask Meta anything.
            let held = h
                .webhook(&common::meta::call_connected(
                    WABA,
                    PN,
                    common::SAMPLE_CALL_ID,
                ))
                .await;
            assert_eq!(held.status, StatusCode::OK, "{}", held.text);
            let key = h.tenant_key(TENANT, &Scope::ALL).await;
            let key = match (operation.keyed, operation.admin()) {
                (false, _) => None,
                (true, true) => Some(admin.as_str()),
                (true, false) => Some(key.as_str()),
            };
            h.graph
                .push_bytes(*status, "application/json", body.clone().into_bytes());
            let reply = h.call(sample_call(&operation, &sample, key)).await;
            let label = format!("{} <- {status}", operation.label());
            assert!(!reply.text.contains(SENTINEL), "{label}: {}", reply.text);
            if h.graph.remaining() == 1 {
                quiet.insert(operation.label());
                continue;
            }
            calling.insert(operation.label());
            if BEST_EFFORT.contains(&operation.label().as_str()) {
                assert_eq!(reply.status, StatusCode::NO_CONTENT, "{label}");
                assert!(reply.text.is_empty(), "{label}");
                continue;
            }
            if *status == 200 && SUCCESS_ON_ANY_200.contains(&operation.label().as_str()) {
                assert!(reply.status.is_success(), "{label}: {}", reply.status);
                continue;
            }
            assert!(
                reply.status.is_client_error() || reply.status.is_server_error(),
                "{label}: {}",
                reply.status
            );
            let code = reply.code();
            assert!(CODES.iter().any(|(c, _, _)| *c == code), "{label}: {code}");
            if *refuses_object && OBJECT_BY_ID.contains(&operation.label().as_str()) {
                assert_eq!(
                    (reply.status, code.as_str()),
                    (StatusCode::NOT_FOUND, "not_found"),
                    "{label}"
                );
                assert!(reply.json()["error"]["graph"].is_null(), "{label}");
                continue;
            }
            let answered = &reply.json()["error"]["graph"]["details"];
            match details {
                Some(details) if DETAILS_KEPT.contains(&operation.label().as_str()) => {
                    assert_eq!(answered, details, "{label}");
                }
                _ => assert!(answered.is_null(), "{label}: details {answered}"),
            }
            if *status >= 500 || *status == 200 {
                assert!(
                    matches!(code.as_str(), "service_unavailable" | "upstream"),
                    "{label}: {code}"
                );
            }
        }
    }
    let listed: BTreeSet<String> = CALLS_META.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(calling, listed, "the operations that call Meta");
    assert!(
        calling.is_disjoint(&quiet),
        "an operation called Meta for some answers only"
    );
    assert!(quiet.len() >= 15, "{quiet:?}");
}

/// `may_have_been_sent` and `retryable` are the library's.
#[tokio::test]
async fn sent_and_retryable_are_the_librarys() {
    for (status, code, sent, retryable) in [
        (400, 100, false, false),
        (500, 131000, true, true),
        (429, 130429, false, true),
    ] {
        let h = Harness::new();
        h.tenant(TENANT).await;
        h.connect(TENANT, WABA, &[PN], "TOKEN").await;
        let key = h.tenant_key(TENANT, &[Scope::Numbers]).await;
        h.graph.push_json(status, graph_error(code));
        let reply = h
            .call(Call::new(Method::DELETE, format!("/v1/wabas/{WABA}")).key(&key))
            .await;
        let body = reply.json();
        assert_eq!(body["error"]["may_have_been_sent"], sent, "{code}");
        assert_eq!(body["error"]["retryable"], retryable, "{code}");
        assert!(reply.status.as_u16() >= 400);
    }
    // A status the design keeps for a service condition.
    assert_eq!(code_info("timeout").unwrap().0, StatusCode::GATEWAY_TIMEOUT);
}

/// Roadmap M3f: the hosted claim, the several-WABA completion and the pool
/// answer only codes the design's table (section 5.2) lists, with the
/// statuses the OpenAPI document declares for them: no code of their own.
/// Decisive: a route answering a code the design does not list, or a
/// document declaring a status the table gives another code.
#[test]
fn the_m3f_routes_use_only_the_designs_codes() {
    let design = design();
    let used = [
        ("not_found", 404),
        ("waba_owned_by_another_tenant", 409),
        ("signup_not_configured", 409),
        ("invalid_request", 422),
        ("onboarding_failed", 502),
        ("forbidden", 403),
    ];
    for (code, status) in used {
        assert_eq!(design.get(code), Some(&status), "{code}");
    }
    let spec: Value = serde_json::from_str(include_str!("../openapi/v1.json")).unwrap();
    for (path, method) in [
        ("/v1/admin/signup/hosted", "post"),
        ("/v1/admin/pre-verified-numbers", "post"),
        ("/v1/admin/pre-verified-numbers/{id}/verify", "post"),
        ("/v1/admin/pre-verified-numbers/{id}/reservation", "put"),
    ] {
        let responses = spec["paths"][path][method]["responses"]
            .as_object()
            .unwrap_or_else(|| panic!("{method} {path} has no responses"));
        for status in responses.keys().filter(|s| s.as_str() != "default") {
            let status: u16 = status.parse().unwrap();
            assert!(
                status < 300 || design.values().any(|s| *s == status),
                "{method} {path} declares {status}, which no code of the table has"
            );
        }
    }
}
