// SPDX-License-Identifier: Apache-2.0
// Generated from openapi/openapi.json by scripts/gen.ts. Do not edit.

export interface paths {
    "/api/v1/auth/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Signs in with username and password. Browsers receive an HttpOnly
         *     cookie; native clients (`X-Rosela-Client: native`) receive the token.
         */
        post: operations["login"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/logout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["logout"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in user, their facilities and permissions per facility. */
        get: operations["getMe"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/mfa/methods": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Second factors of the account that is waiting to sign in */
        get: operations["pendingMfaMethods"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/mfa/passkey/finish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Second factor with a passkey, step 2: checks the signature and completes
         *     the sign-in with a new session token.
         */
        post: operations["finishPasskeySignIn"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/mfa/passkey/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Second factor with a passkey, step 1: options for `navigator.credentials.get()`. */
        post: operations["startPasskeySignIn"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/mfa/totp/confirm": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Turns MFA on and returns ten one-time recovery codes. Signs out every
         *     other session of the user.
         */
        post: operations["confirmTotp"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/mfa/totp/setup": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["startTotpSetup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/mfa/verify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Completes a login that needs a second factor. Issues a new session token. */
        post: operations["verifyMfa"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/notifications": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Security notices for the current user, newest first. */
        get: operations["listNotifications"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/notifications/{notification_id}/read": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["markNotificationRead"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/notifications/read-all": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["markAllNotificationsRead"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/oidc": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Whether single sign-on is offered, and the provider's name */
        get: operations["ssoStatus"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/oidc/callback": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Where the provider sends the browser back
         * @description Redirects to the web app: home, the sign-in page for the second factor
         *     (`?sso=mfa`), the account security page after linking, or the sign-in
         *     page with `?sso_error=<code>`.
         */
        get: operations["ssoCallback"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/oidc/identities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listSsoIdentities"];
        put?: never;
        post?: never;
        /** Removes the provider accounts linked to the signed-in account */
        delete: operations["unlinkSsoIdentities"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/oidc/link": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Starts linking a provider account to the signed-in account */
        post: operations["ssoLink"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/oidc/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Sends the browser to the identity provider */
        get: operations["ssoStart"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/passkeys": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The current user's passkeys. */
        get: operations["listPasskeys"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/passkeys/{passkey_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Removes a passkey. The account's only second factor cannot be removed. */
        delete: operations["deletePasskey"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/passkeys/register/finish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Stores the new passkey. The account's first second factor also turns
         *     two-step verification on, returns recovery codes and signs out every
         *     other session.
         */
        post: operations["finishPasskeyRegistration"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/passkeys/register/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Starts adding a passkey: options for `navigator.credentials.create()`. */
        post: operations["startPasskeyRegistration"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/password": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Changes the signed-in user's password; other sessions end */
        post: operations["changePassword"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/refresh": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Native clients: trades a refresh token for a new access token and a new
         *     refresh token. The old refresh token stops working; presenting it again
         *     signs the device out.
         */
        post: operations["refreshToken"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/sessions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Devices where the current user is signed in. */
        get: operations["listSessions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/sessions/{session_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Signs out one device of the current user. */
        delete: operations["revokeSession"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/auth/sessions/revoke-others": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Signs out every other device of the current user. */
        post: operations["revokeOtherSessions"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/clinical-forms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Every clinical form that can be filled */
        get: operations["listClinicalForms"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/clinical-forms/{code}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The questions, scoring and sources of a form */
        get: operations["getClinicalForm"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/display/beds": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Beds per care class for the lobby display (counts only) */
        get: operations["displayBeds"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/display/board": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What the queue display shows now (numbers and initials only) */
        get: operations["displayBoard"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/display/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Live calls for the queue display
         * @description `queue.called` carries `unit_name`, `queue_code` and `initials`; announce
         *     it unless its `call_voice` is `workstation` (the unit's staff computers
         *     say it). `queue.changed` means the board should be reloaded. Only events of
         *     the units the display serves are sent. `device.changed` means an admin
         *     changed this display's units or mode: read `/devices/me` again. The
         *     stream sends `stream.ended` and closes when the device is revoked.
         */
        get: operations["displayEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/kiosk/identify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Checks a returning patient's record number or NIK with their birth date */
        post: operations["kioskIdentify"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/kiosk/menu": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What the kiosk offers on its start screen */
        get: operations["kioskMenu"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/kiosk/service-tickets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** A patient takes a number of the cashier, pharmacy or laboratory */
        post: operations["kioskServiceTicket"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/kiosk/services": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Polyclinics with a doctor's schedule today */
        get: operations["kioskServices"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/kiosk/visits": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** A returning patient takes a queue number */
        post: operations["kioskRegister"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Called by the device: who it is, which facility and units it serves and its mode */
        get: operations["deviceSelf"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/devices/pair": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Called by the device: exchanges the pairing code for a device token */
        post: operations["pairDevice"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Live events for the signed-in user
         * @description `notification` means a new security notice (reload the list);
         *     `session.ended` lists sessions that were ended. When the stream's own
         *     session ends, it sends that event and closes. Events published while
         *     the client was disconnected are not repeated: reload state after a
         *     reconnect.
         */
        get: operations["stream"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listFacilities"];
        put?: never;
        post: operations["createFacility"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/asset-work": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Repairs and other work; without the right to read all, one's own requests */
        get: operations["listAssetWork"];
        put?: never;
        /** Reports something broken or asks for other work */
        post: operations["requestAssetWork"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/asset-work/{work_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Starts, finishes or cancels work */
        post: operations["updateAssetWork"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/assets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The register */
        get: operations["listAssets"];
        put?: never;
        /** Registers a piece */
        post: operations["createAsset"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/assets/{asset_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One piece with where it went and the work on it */
        get: operations["getAsset"];
        /** Changes what is known about a piece, not its place */
        put: operations["updateAsset"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/assets/{asset_id}/movements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Moves, lends, takes back or retires a piece */
        post: operations["moveAsset"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/audit-events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Audit events of one facility, newest first. */
        get: operations["listAuditEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bank-payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listBankPayments"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bank-payments/{payment_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getBankPayment"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bank-payments/{payment_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancelBankPayment"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bank-payments/{payment_id}/check": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Asks the bank how the payment stands; settles the invoice once paid */
        post: operations["checkBankPayment"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/billing/day": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The cashier's day: visits with what they owe, and money received */
        get: operations["cashierDay"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/billing/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Live changes of what the cashier can charge
         * @description `billing.changed` carries `visit_id`: reload the day. Events missed
         *     while disconnected are not repeated.
         */
        get: operations["billingEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/billing/unit-tariffs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The tariffs each outpatient polyclinic charges by itself */
        get: operations["listUnitTariffs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/billing/unit-tariffs/{unit_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Chooses the registration and consultation tariffs of a polyclinic */
        put: operations["setUnitTariff"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/antrean": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getAntreanSettings"];
        /** Saves the Mobile JKN queue settings; the user key and password are kept when left empty */
        put: operations["saveAntreanSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/aplicares": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getAplicaresSettings"];
        /** Turns bed availability for BPJS on or off and sets the class codes */
        put: operations["saveAplicaresSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/aplicares/rooms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Every room with what BPJS was last told */
        get: operations["listAplicaresRooms"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/aplicares/send": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sends every room to BPJS again */
        post: operations["sendAplicaresRooms"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/doctors/{employee_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["setBpjsDoctorCode"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/mappings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getBpjsMappings"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/participant": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Checks a participant by card number or NIK for today */
        get: operations["getBpjsParticipant"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/referrals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Referrals of a participant from primary care and other hospitals */
        get: operations["listBpjsReferrals"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getBpjsSettings"];
        /** Saves the facility's VClaim credentials; the secret and user key are kept when left empty */
        put: operations["saveBpjsSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/bpjs/units/{unit_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["setBpjsPoliCode"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cash-categories": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Categories of the cash book */
        get: operations["listCashCategories"];
        put?: never;
        /** Adds a category to the cash book */
        post: operations["createCashCategory"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cash-categories/{category_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes a category of the cash book */
        put: operations["updateCashCategory"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cash-entries": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The cash book of a period */
        get: operations["listCashEntries"];
        put?: never;
        /** Records other income or an expense */
        post: operations["createCashEntry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cash-entries/{entry_id}/void": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Cancels an entry of the cash book */
        post: operations["voidCashEntry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cashier-shifts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Cashier shifts of a period */
        get: operations["listCashierShifts"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cashier-shifts/close": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Ends the shift with the cash counted */
        post: operations["closeCashierShift"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cashier-shifts/current": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in user's open shift */
        get: operations["getCurrentCashierShift"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cashier-shifts/open": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Starts a shift with the cash in the drawer */
        post: operations["openCashierShift"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Claims of a period, their totals and the visits ready to be claimed */
        get: operations["claimOverview"];
        put?: never;
        /** Prepares the claim of a visit from its record, or prepares it again */
        post: operations["prepareClaim"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims/{claim_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getClaim"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims/{claim_id}/final": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Confirms a grouped claim in E-Klaim */
        post: operations["finaliseClaim"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims/{claim_id}/group": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sends the claim's data to E-Klaim and runs the INA-CBG grouper */
        post: operations["groupClaim"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims/{claim_id}/reopen": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Opens a final claim for changes again */
        post: operations["reopenClaim"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims/{claim_id}/send": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sends a final claim to BPJS Kesehatan through E-Klaim */
        post: operations["sendClaim"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/claims/eklaim": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getEklaimSettings"];
        put: operations["saveEklaimSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/collections": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Bills to guarantors and BPJS */
        get: operations["listCollections"];
        put?: never;
        /** Bills several receivables at once */
        post: operations["createCollection"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/collections/{collection_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A bill with what is on it */
        get: operations["getCollection"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/collections/{collection_id}/decision": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Approves or cancels a draft bill */
        post: operations["decideCollection"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/collections/{collection_id}/payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records one payment for a whole bill */
        post: operations["payCollection"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cost-requests": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Requests for a budget: all of them, or only your own */
        get: operations["listCostRequests"];
        put?: never;
        /** Asks for a budget */
        post: operations["createCostRequest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cost-requests/{request_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A request for a budget with its lines */
        get: operations["getCostRequest"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cost-requests/{request_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Takes back a request that was not paid out */
        post: operations["cancelCostRequest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cost-requests/{request_id}/decision": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Approves or refuses a request */
        post: operations["decideCostRequest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/cost-requests/{request_id}/payment": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Pays out an approved request */
        post: operations["payCostRequest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/creditors": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Banks, landlords and others the facility owes */
        get: operations["listCreditors"];
        put?: never;
        /** Adds a creditor */
        post: operations["createCreditor"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/creditors/{creditor_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes a creditor */
        put: operations["updateCreditor"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/deposit-balances": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Patients with money on deposit */
        get: operations["listDepositBalances"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/deposits": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Deposits taken, used and given back in a period */
        get: operations["listDeposits"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/devices": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listDevices"];
        put?: never;
        /** Adds a device and returns its one-time pairing code */
        post: operations["createDevice"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/devices/{device_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Signs the device out for good */
        delete: operations["revokeDevice"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/devices/{device_id}/pairing-code": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** A new pairing code; the device's current token stops working */
        post: operations["renewDevicePairing"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/devices/{device_id}/placement": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Sets the units a device serves and, for a queue display, its mode */
        put: operations["placeDevice"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/drugs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listDrugs"];
        put?: never;
        post: operations["createDrug"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/drugs/{drug_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateDrug"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/emergency/arrivals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Registers an arrival at the emergency department */
        post: operations["registerEmergencyArrival"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/emergency/board": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Patients in the emergency department, most urgent first */
        get: operations["emergencyBoard"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getEmergencyVisit"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/disposition": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Ends an emergency visit with its disposition */
        post: operations["recordEmergencyDisposition"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/triage": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["recordEmergencyTriage"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/employees": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listEmployees"];
        put?: never;
        post: operations["createEmployee"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/employees/{employee_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateEmployee"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fee-payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Fees paid out in a period */
        get: operations["listFeePayments"];
        put?: never;
        /** Pay a person's fees of a period */
        post: operations["payFees"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fee-payments/{payment_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A payment and the shares it covers */
        get: operations["getFeePayment"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fee-payments/{payment_id}/void": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Cancel a payment; its shares are unpaid again */
        post: operations["voidFeePayment"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fees": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Shares of paid invoices that belong to a person */
        get: operations["listFees"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fees/{fee_id}/employee": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Name who earned a share */
        put: operations["assignFee"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fees/earned": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What each person earned in a period */
        get: operations["feesEarned"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fhir/clients": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listFhirClients"];
        put?: never;
        /** Registers an outside party; its secret is shown only in this answer */
        post: operations["createFhirClient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fhir/clients/{client_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateFhirClient"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/fhir/clients/{client_id}/secret": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Gives an outside party a new secret; the old one and its tokens end */
        post: operations["rotateFhirSecret"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/accounts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listAccounts"];
        put?: never;
        post: operations["createAccount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/accounts/{account_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes an account's name or whether it is in use */
        put: operations["updateAccount"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/accounts/basic": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Adds the basic hospital chart of accounts and posting rules */
        post: operations["useBasicChart"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/catch-up": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Journalises paid and voided invoices that have no journal yet */
        post: operations["financeCatchUp"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/close": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Closes the books up to a day */
        post: operations["closeBooks"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/journals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listJournals"];
        put?: never;
        /** Posts a balanced manual journal */
        post: operations["createJournal"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/journals/{journal_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getJournal"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/journals/{journal_id}/reverse": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Reverses a manual journal */
        post: operations["reverseJournal"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/posting-rules": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listPostingRules"];
        put: operations["savePostingRules"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/reports/balance-sheet": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["balanceSheet"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/reports/cash-flow": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Where cash came from and went to */
        get: operations["cashFlow"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/reports/income-statement": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["incomeStatement"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/reports/ledger": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["accountLedger"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/reports/trial-balance": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["trialBalance"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/finance/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["financeStatus"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/forms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Signed forms of a period with a recap by level */
        get: operations["getFormRegister"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/forms/{form_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getForm"];
        /** Saves the author's draft, and signs it when asked to */
        put: operations["updateForm"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/forms/{form_id}/correct": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Corrects a signed form with a new signed one */
        post: operations["correctForm"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/forms/{form_id}/void": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Marks a form as entered in error, or drops a draft */
        post: operations["voidForm"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/guarantors": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Insurers and companies that pay for patients */
        get: operations["listGuarantors"];
        put?: never;
        /** Adds a guarantor */
        post: operations["createGuarantor"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/guarantors/{guarantor_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes a guarantor */
        put: operations["updateGuarantor"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/attendance": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listAttendance"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/attendance/{attendance_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Corrects the times of an attendance, with a reason */
        put: operations["correctAttendance"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/leave": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listLeave"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/leave/{leave_id}/decide": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Approves or rejects a leave request */
        post: operations["decideLeave"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in employee's shift, attendance and leave */
        get: operations["myAttendance"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/me/clock-in": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["clockIn"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/me/clock-out": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["clockOut"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/me/leave": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["requestLeave"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/me/leave/{leave_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancelLeave"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/recap": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Rostered, present, absent and leave days of a month per employee */
        get: operations["attendanceRecap"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/roster": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The duty roster of a period with the approved leave in it */
        get: operations["getRoster"];
        /** Sets or clears roster entries */
        put: operations["setRoster"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getHrSettings"];
        put: operations["saveHrSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/shifts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listShifts"];
        put?: never;
        post: operations["createShift"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/hr/shifts/{shift_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateShift"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/identity": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes the facility's name and letterhead */
        put: operations["setFacilityIdentity"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/admissions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Patients in the wards, and those discharged in the last 7 days */
        get: operations["listAdmissions"];
        put?: never;
        /** Admits a patient to a free bed */
        post: operations["admitPatient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getAdmission"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/attending": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Hands the patient to another attending doctor (DPJP) */
        put: operations["setAttendingDoctor"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/discharge": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Discharges the patient with the discharge summary */
        post: operations["dischargePatient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/transfer": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Moves the patient to another free bed */
        post: operations["transferPatient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/availability": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Beds per care class: capacity, free and occupied */
        get: operations["bedAvailability"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/beds/{bed_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes a bed's status (cleaned, out of use) or takes it out of use */
        put: operations["updateBed"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/board": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Every bed of the wards with its status and patient */
        get: operations["bedBoard"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/class-tariffs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The daily tariff of each care class */
        get: operations["listClassTariffs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/class-tariffs/{care_class}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["setClassTariff"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/pending": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Emergency patients admitted by the doctor who have no bed yet */
        get: operations["pendingAdmissions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/rooms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Rooms of the wards with their beds */
        get: operations["listRooms"];
        put?: never;
        post: operations["createRoom"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/rooms/{room_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateRoom"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/inpatient/rooms/{room_id}/beds": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["addBed"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoice-lodgings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Invoices suppliers handed in */
        get: operations["listInvoiceLodgings"];
        put?: never;
        /** Takes in invoices of a supplier */
        post: operations["createInvoiceLodging"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoice-lodgings/{lodging_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One hand-in with its invoices */
        get: operations["getInvoiceLodging"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoice-lodgings/{lodging_id}/decision": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Validates the invoices or sends them back */
        post: operations["decideInvoiceLodging"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoice-settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Settings of the invoices */
        get: operations["getInvoiceSettings"];
        /** Changes the settings of the invoices */
        put: operations["saveInvoiceSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoices/{invoice_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One invoice with its payment, as printed on the receipt */
        get: operations["getInvoice"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoices/{invoice_id}/bank-payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Issues a virtual account or a dynamic QRIS for the invoice's total */
        post: operations["issueBankPayment"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoices/{invoice_id}/pay": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Takes payment in full, in cash or by card on the EDC terminal */
        post: operations["payInvoice"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/invoices/{invoice_id}/void": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Voids an invoice with a reason; money is given back outside the system */
        post: operations["voidInvoice"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/antibiogram": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Susceptibility per organism over a period */
        get: operations["getAntibiogram"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/microbiology-terms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Organisms and antibiotics reported before */
        get: operations["getMicrobiologyTerms"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/orders": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The laboratory's orders of a day, newest first */
        get: operations["listLabOrders"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/orders/{order_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getLabOrder"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Cancels an order without released results; it is not charged */
        post: operations["cancelLabOrder"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/collect": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** The specimen was taken and labelled */
        post: operations["collectLabSpecimen"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/results": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Enters results; after validation each change is a correction with a reason */
        put: operations["enterLabResults"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/orders/{order_id}/validate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Validates and releases the results */
        post: operations["validateLabOrder"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/panels": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Tests that are ordered as one */
        get: operations["listLabPanels"];
        put?: never;
        post: operations["createLabPanel"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/panels/{panel_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateLabPanel"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/studies": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Open studies, or those ordered in a period */
        get: operations["listStudies"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/studies/{study_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One study with its reports */
        get: operations["getStudy"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/studies/{study_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Cancels a study that has no released report */
        post: operations["cancelStudy"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/studies/{study_id}/receive": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** The specimen reached the laboratory */
        post: operations["receiveSpecimen"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/studies/{study_id}/report": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Saves the report as a draft, or releases it */
        put: operations["reportStudy"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/study-exams": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The examinations of pathology and microbiology */
        get: operations["listStudyExams"];
        put?: never;
        /** Adds an examination */
        post: operations["createStudyExam"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/study-exams/{exam_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes an examination */
        put: operations["updateStudyExam"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/tests": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listLabTests"];
        put?: never;
        post: operations["createLabTest"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/lab/tests/{test_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateLabTest"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/notes/{note_id}/correct": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Corrects a signed note with a new one (author only, within 2 x 24 hours) */
        post: operations["correctNote"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/nutrition/diets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listDiets"];
        put?: never;
        post: operations["createDiet"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/nutrition/diets/{diet_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateDiet"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/nutrition/meal-list": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The patients in a bed on a day with the diet in force for one meal */
        get: operations["mealList"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Finds patients by medical record number, NIK or name */
        get: operations["searchPatients"];
        put?: never;
        /** Registers a new patient with the next medical record number */
        post: operations["createPatient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Opens a patient's identity (recorded in the audit log) */
        get: operations["getPatient"];
        /** Corrects a patient's identity; the medical record number stays */
        put: operations["updatePatient"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listAllergies"];
        put?: never;
        post: operations["addAllergy"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies/{allergy_id}/remove": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sets an allergy aside (recorded by mistake); it stays in the record */
        post: operations["removeAllergy"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/deposit": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A patient's deposit and its history */
        get: operations["getPatientDeposit"];
        put?: never;
        /** Takes a deposit or gives it back */
        post: operations["recordDeposit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/forms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed forms of a patient over all visits, newest first */
        get: operations["listPatientForms"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/portal": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getPortalAccess"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/portal/invite": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Invites the patient to the portal, or again after a forgotten password;
         *     the activation code is shown only in this answer
         */
        post: operations["invitePortal"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/portal/revoke": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["revokePortal"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/patients/{patient_id}/visits": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The patient's latest visits */
        get: operations["listPatientVisits"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payable-payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Payments to suppliers and creditors in a period */
        get: operations["listPayablePayments"];
        put?: never;
        /** Pays one or more debts to one supplier or creditor */
        post: operations["payPayables"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payables": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What the facility owes */
        get: operations["listPayables"];
        put?: never;
        /** Writes down a debt that no goods receipt made */
        post: operations["createPayable"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payables/{payable_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A debt with its payments */
        get: operations["getPayable"];
        /** Corrects an open debt to match the invoice */
        put: operations["changePayable"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payables/{payable_id}/void": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Cancels a debt that was not paid at all */
        post: operations["voidPayable"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payments/gateway": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getPaymentGateway"];
        /** Saves the facility's SNAP settings; secrets left empty are kept */
        put: operations["savePaymentGateway"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payments/reconciliation": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getReconciliation"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payments/statement": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Reads the account statement of a day from the bank and matches it */
        post: operations["fetchBankStatement"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/payments/statement/{line_id}/match": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["matchStatementLine"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Live changes of the pharmacy's work list
         * @description `pharmacy.changed` carries `prescription_id` and `status`: reload the
         *     list. Events missed while disconnected are not repeated.
         */
        get: operations["pharmacyEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/prescriptions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Prescriptions sent to the pharmacy from the visits of a day, oldest first */
        get: operations["listPharmacyPrescriptions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One prescription with the patient's allergies and diagnoses */
        get: operations["getPharmacyPrescription"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/dispense": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Hands a reviewed prescription over, with what was given of each item */
        post: operations["dispensePrescription"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/review": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records the pharmacist's review (telaah resep); every check must pass */
        post: operations["reviewPrescription"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/receipts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records goods received from a supplier, by batch */
        post: operations["receiveStock"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stock": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Stock of each active drug, in one store or all stores */
        get: operations["listStock"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stock-counts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Posts a stock count (stok opname); differences are booked as adjustments */
        post: operations["postStockCount"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stock-documents": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Receipts, transfers and stock counts, newest first */
        get: operations["listStockDocuments"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stock-documents/{document_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getStockDocument"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/ledger": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The stock card (kartu stok) of a drug in a store, newest first */
        get: operations["stockLedger"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The batches of one drug with stock, earliest expiry first */
        get: operations["listStockLots"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stores": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listStores"];
        put?: never;
        post: operations["createStore"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/stores/{store_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateStore"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/suppliers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listSuppliers"];
        put?: never;
        post: operations["createSupplier"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/suppliers/{supplier_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateSupplier"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/pharmacy/transfers": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Moves batches from one store to another */
        post: operations["transferStock"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/phrases": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The phrases and templates of a list */
        get: operations["listPhrases"];
        put?: never;
        /** Adds a phrase or template */
        post: operations["createPhrase"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/phrases/{phrase_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes a phrase or template, or stops offering it */
        put: operations["updatePhrase"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/quality/forms/{code}/evaluate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Checks and grades answers without saving them */
        post: operations["evaluateQualityForm"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/quality/records": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The records of a period; without the right to read all, one's own */
        get: operations["listQualityRecords"];
        put?: never;
        /** Records an incident, audit, surveillance day or sanitation reading */
        post: operations["createQualityRecord"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/quality/records/{record_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One record with what was done about it */
        get: operations["getQualityRecord"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/quality/records/{record_id}/follow-ups": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Adds what was found or done about an incident, and closes it if asked */
        post: operations["followUpQualityRecord"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/quality/records/{record_id}/void": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Marks a record as entered in error */
        post: operations["voidQualityRecord"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/quality/summary": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Counts, sums and rates of a form over time */
        get: operations["getQualitySummary"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/queue": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Today's queue of one polyclinic, in queue order */
        get: operations["listQueue"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/queue/call-next": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Calls the next patient: the first ready for the doctor, else the first waiting */
        post: operations["callNext"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/queue/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Live queue changes of the facility
         * @description `queue.changed` carries `unit_id`, `visit_id` and `status`: reload that
         *     unit's queue. `queue.called` carries the number and initials of a call.
         *     Events missed while disconnected are not repeated.
         */
        get: operations["queueEvents"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/exams": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listRadiologyExams"];
        put?: never;
        post: operations["createRadiologyExam"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/exams/{exam_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateRadiologyExam"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/orders": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Orders of a day; with `status=ordered` and `modality`, the worklist a
         *     PACS or RIS bridge turns into a DICOM Modality Worklist
         */
        get: operations["listRadiologyOrders"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getRadiologyOrder"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancelRadiologyOrder"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/perform": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["performRadiology"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/report": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Writes the radiologist's report, or an addendum with a reason */
        post: operations["reportRadiology"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/radiology/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getRadiologySettings"];
        /** Sets the PACS viewer URL template (`{accession}`, `{study_uid}`) */
        put: operations["saveRadiologySettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/receivables": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What patients, guarantors, BPJS and others owe */
        get: operations["listReceivables"];
        put?: never;
        /** Writes down a service outside a visit, or a loan */
        post: operations["createReceivable"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/receivables/{receivable_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A receivable with its payments */
        get: operations["getReceivable"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/receivables/{receivable_id}/payments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records a payment or a write-off */
        post: operations["payReceivable"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/reports/datasets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What the user can count, by what */
        get: operations["listReportDatasets"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/reports/inpatient": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The inpatient census of each ward with BOR, ALOS, TOI, BTO, GDR and NDR */
        get: operations["inpatientReport"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/reports/morbidity": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Cases by ICD-10 code, age group and sex */
        get: operations["morbidityReport"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/reports/outpatient": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Outpatient and emergency visits per unit by new and returning patients */
        get: operations["outpatientReport"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/reports/pivot": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Counts records by their properties. A POST because of its filters; it
         *     changes nothing.
         */
        post: operations["pivotReport"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/roles": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listRoles"];
        put?: never;
        post: operations["createRole"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/roles/{role_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateRole"];
        post?: never;
        delete: operations["deleteRole"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/rounds": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in practitioner's open visits, or every open visit of a unit */
        get: operations["listRounds"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/satusehat/check": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Asks SATUSEHAT for an access token with the stored settings */
        post: operations["checkSatusehat"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/satusehat/locations/{unit_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Sets the SATUSEHAT Location of a polyclinic */
        put: operations["setSatusehatLocation"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/satusehat/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The facility's SATUSEHAT settings (never the client secret) and the
         *     Location of each polyclinic
         */
        get: operations["getSatusehatSettings"];
        /** Saves the SATUSEHAT settings; the secret is kept when left empty */
        put: operations["saveSatusehatSettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/satusehat/submissions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What was sent for the visits of a day */
        get: operations["listSatusehatSubmissions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/satusehat/submissions/{visit_id}/resend": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sends a visit again once its problem was fixed */
        post: operations["resendSatusehat"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/schedules": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Practice schedules of practitioners per outpatient unit */
        get: operations["listSchedules"];
        put?: never;
        post: operations["createSchedule"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/schedules/{schedule_id}/active": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Turns a practice schedule on or off */
        put: operations["setScheduleActive"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-leads": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The doctors responsible for the supporting services */
        get: operations["listServiceLeads"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-leads/{service}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Sets the doctor responsible for a service; answers all of them */
        put: operations["setServiceLead"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-tickets": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Today's queue numbers of a service unit */
        get: operations["listServiceTickets"];
        put?: never;
        /** Gives a new number of a service unit */
        post: operations["createServiceTicket"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/call": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Calls a number (again), also one that was skipped */
        post: operations["callServiceTicket"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/serve": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** The patient of a called number was served */
        post: operations["serveServiceTicket"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/skip": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Nobody came to a called number; it can be called again later */
        post: operations["skipServiceTicket"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/service-tickets/call-next": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Calls the first waiting number of a service unit to a counter */
        post: operations["callNextServiceTicket"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/statistics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Visits, patients, diagnoses, the emergency department, orders and receipts over a range of days */
        get: operations["getStatistics"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/documents": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Requests, orders and stock documents; without the right to read all, one's own */
        get: operations["listSupplyDocuments"];
        put?: never;
        /** Makes a document; one that moves stock does so at once */
        post: operations["createSupplyDocument"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** One document with its lines */
        get: operations["getSupplyDocument"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/close": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Ends a request, proposal or order that is not followed any further */
        post: operations["closeSupplyDocument"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/decide": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Grants or refuses a request or purchase proposal */
        post: operations["decideSupplyDocument"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/items": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The items of the store with their stock */
        get: operations["listSupplyItems"];
        put?: never;
        /** Adds an item */
        post: operations["createSupplyItem"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/items/{item_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Changes an item; its stock changes through documents */
        put: operations["updateSupplyItem"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/supplies/items/{item_id}/movements": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The stock card of an item, newest first */
        get: operations["listSupplyMovements"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The operations of a day, or of one visit */
        get: operations["listSurgeryBookings"];
        put?: never;
        post: operations["bookSurgery"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getSurgeryBooking"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancelSurgery"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/checklist": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records one phase of the surgical safety checklist */
        post: operations["recordSurgeryChecklist"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/complete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["completeSurgery"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/report": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["writeOperationReport"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/schedule": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["rescheduleSurgery"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["startSurgery"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/theatres": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listTheatres"];
        put?: never;
        post: operations["createTheatre"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/surgery/theatres/{theatre_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateTheatre"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/tariffs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listTariffs"];
        put?: never;
        post: operations["createTariff"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/tariffs/{tariff_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** A tariff, how it is shared and its prices per payer and care class */
        get: operations["getTariff"];
        /** Change a tariff, its shares and its prices */
        put: operations["updateTariff"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/telemetry": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getTelemetrySettings"];
        put: operations["updateTelemetrySettings"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/telemetry/preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** What the current settings would send ("Lihat contoh data"). */
        get: operations["previewTelemetry"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/time-zone": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Changes the facility's time zone (WIB, WITA or WIT), which decides the
         *     day of each visit
         */
        put: operations["setFacilityTimeZone"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/units": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listUnits"];
        put?: never;
        post: operations["createUnit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/units/{unit_id}/call-voice": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Sets where the calls of a unit are said out loud */
        put: operations["setUnitCallVoice"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/users": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listUsers"];
        put?: never;
        /** Creates an account with a temporary password and roles in this facility */
        post: operations["createUser"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/users/{user_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /**
         * Changes the display name and the roles in this facility
         * @description Returns 204 when no role is left, because the account is then no longer
         *     part of this facility.
         */
        put: operations["updateUser"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/users/{user_id}/activate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Lets the account sign in again */
        post: operations["activateUser"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/users/{user_id}/deactivate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Blocks sign-in and ends every session of the account */
        post: operations["deactivateUser"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/users/{user_id}/reset-password": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sets a temporary password and ends every session of the account */
        post: operations["resetUserPassword"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listVisits"];
        put?: never;
        /** Registers today's visit and gives out a queue number */
        post: operations["createVisit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getVisit"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Extra charges and discounts of a visit */
        get: operations["listAdjustments"];
        put?: never;
        /** Adds an extra charge or a discount to an unpaid visit */
        post: operations["addAdjustment"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments/{adjustment_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        /** Takes an extra charge or a discount off again */
        delete: operations["removeAdjustment"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The SEP and control letters of a visit */
        get: operations["getVisitBpjs"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/call": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Calls the patient (again) */
        post: operations["callVisit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Cancels a visit that has not reached the doctor yet */
        post: operations["cancelVisit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/control-letters": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Issues a control letter for a later visit, on the visit's SEP */
        post: operations["createControlLetter"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Codes an ICD-10 diagnosis for the visit */
        post: operations["addDiagnosis"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses/{diagnosis_id}/remove": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sets a diagnosis aside; it stays in the record with the reason */
        post: operations["removeDiagnosis"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/finish": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** The examination is finished */
        post: operations["finishVisit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The forms of a visit; other people's drafts are left out */
        get: operations["listVisitForms"];
        put?: never;
        post: operations["createForm"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms/{code}/evaluate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Scores answers without saving them */
        post: operations["evaluateForm"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/forms/{code}/series": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed records of one form at a visit, side by side */
        get: operations["getFormSeries"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/invoice": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Prepares the invoice of a finished visit, or brings an open one up to date */
        post: operations["prepareInvoice"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The laboratory orders of a visit; results show once validated */
        get: operations["listVisitLabOrders"];
        put?: never;
        /** Orders laboratory tests for a visit during its examination */
        post: operations["orderLabTests"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-studies": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The pathology and microbiology studies of a visit */
        get: operations["listVisitStudies"];
        put?: never;
        /** Orders the examination of a specimen */
        post: operations["orderStudy"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/note": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Saves the signed-in user's draft CPPT/SOAP note of the visit */
        put: operations["saveNoteDraft"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/note/sign": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Signs the draft note; with `finish`, ends the examination */
        post: operations["signNote"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getNutritionRecord"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/care-notes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["writeNutritionCareNote"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/diet-orders": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["orderDiet"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/intake": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records how much of a served tray was eaten */
        post: operations["recordMealIntake"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/meals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Records the tray of a meal as served, refused or not served */
        post: operations["serveMeal"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/screenings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Screens the patient with the Malnutrition Screening Tool (MST) */
        post: operations["screenNutrition"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        /** Replaces the draft prescription of the visit */
        put: operations["savePrescription"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription/submit": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sends the draft prescription of an inpatient to the pharmacy now */
        post: operations["submitPrescription"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Codes an ICD-9-CM procedure for the visit */
        post: operations["addProcedure"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures/{procedure_id}/remove": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sets a procedure aside; it stays in the record with the reason */
        post: operations["removeProcedure"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/radiology-orders": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listVisitRadiologyOrders"];
        put?: never;
        /** Orders radiology examinations for a visit, one order per examination */
        post: operations["orderRadiology"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/record": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The record of a visit for the examination screen (recorded in the audit log) */
        get: operations["getClinicalRecord"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/sep": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Issues the SEP of a BPJS visit */
        post: operations["createSep"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/sep/delete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Deletes the SEP of a visit at BPJS, with a reason */
        post: operations["deleteSep"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/skip": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Skips a called patient who did not come; they can be called back later */
        post: operations["skipVisit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** The patient is with the doctor */
        post: operations["startVisit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Vital signs of a visit, newest first */
        get: operations["listVitals"];
        put?: never;
        /** Records vital signs at triage; a waiting patient becomes ready */
        post: operations["recordVitals"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/health": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Liveness check; does not touch the database. */
        get: operations["getHealth"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/payments/snap/{facility_id}/notify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Notification from the bank (SNAP); signed with the notification secret */
        post: operations["snapNotify"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/permissions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The permission catalogue */
        get: operations["listPermissions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/activate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Sets the password with the activation code and signs in */
        post: operations["portalActivate"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/facilities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Facilities a patient can sign in to */
        get: operations["portalFacilities"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/invoices": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["portalInvoices"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/lab-results": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["portalLabResults"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/login": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["portalLogin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/logout": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["portalLogout"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in patient, with the session's CSRF token */
        get: operations["portalMe"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/radiology-reports": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["portalRadiologyReports"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/portal/visits": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["portalVisits"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/setup": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * First-run wizard. Works only while no user exists, and only with the
         *     setup token from the API log or configuration.
         */
        post: operations["runSetup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/setup/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["getSetupStatus"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/setup/telemetry-preview": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** The exact data that the chosen options would send. Nothing is stored. */
        post: operations["previewSetupTelemetry"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/.well-known/openid-configuration": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The OpenID Connect discovery document, also served at
         *     `/.well-known/openid-configuration`
         */
        get: operations["ssoDiscovery"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/authorize": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Starts or completes a sign-in for an application. Without a session
         *     the browser goes to the sign-in page and comes back here.
         */
        get: operations["ssoAuthorize"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/clients": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["listSsoClients"];
        put?: never;
        /** Registers an application; its secret is shown only in this answer */
        post: operations["createSsoClient"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/clients/{client_id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["updateSsoClient"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/clients/{client_id}/secret": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Gives a confidential application a new secret */
        post: operations["rotateSsoSecret"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/consent": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The application and scopes the consent page asks about */
        get: operations["getSsoConsent"];
        put?: never;
        /** The signed-in user's answer on the consent page */
        post: operations["decideSsoConsent"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/jwks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["ssoJwks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/token": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Exchanges an authorization code for an access token and an ID token */
        post: operations["ssoToken"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/sso/userinfo": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Claims about the user of an access token */
        get: operations["ssoUserinfo"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/surgery/checklist": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The items of each phase of the WHO Surgical Safety Checklist */
        get: operations["surgeryChecklistItems"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/telemetry/release": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * The newest Rosela release the registry reported, if the update check
         *     is on; empty otherwise
         */
        get: operations["latestRelease"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/terminology/icd9cm": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Searches ICD-9-CM procedure codes */
        get: operations["searchIcd9cm"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/api/v1/terminology/icd10": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["searchIcd10"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/fhir/r4/auth/token": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Exchanges a FHIR client's id and secret for an access token
         *     (client credentials)
         */
        post: operations["fhirToken"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        Account: {
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            /** @description Cash in hand or at the bank. */
            is_cash: boolean;
            kind: components["schemas"]["AccountKind"];
            name: string;
        };
        AccountInput: {
            /** @description Ignored when changing an account, like its kind. */
            code: string;
            is_active?: boolean;
            /** @description Cash in hand or at the bank; unchanged when left out. */
            is_cash?: boolean | null;
            kind: components["schemas"]["AccountKind"];
            name: string;
        };
        /** @enum {string} */
        AccountKind: "asset" | "liability" | "equity" | "revenue" | "expense";
        /** @description A charge or discount added by hand to what a visit owes. */
        Adjustment: {
            /** @example 150000.00 */
            amount: string;
            /** Format: date-time */
            created_at: string;
            created_by_name: string;
            description: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["AdjustmentKind"];
        };
        AdjustmentInput: {
            /**
             * @description Above zero, for a discount too.
             * @example 150000.00
             */
            amount: string;
            /** @description What it is for; patients read it on the invoice. */
            description: string;
            kind: components["schemas"]["AdjustmentKind"];
        };
        /** @enum {string} */
        AdjustmentKind: "extra" | "discount";
        Admission: {
            admission_diagnosis: string;
            admission_note?: string | null;
            /** Format: date-time */
            admitted_at: string;
            admitted_by_name: string;
            /** Format: uuid */
            attending_id: string;
            attending_name: string;
            bed_code?: string | null;
            /** Format: uuid */
            bed_id?: string | null;
            care_class: components["schemas"]["CareClass"];
            discharge?: null | components["schemas"]["Discharge"];
            entitled_class?: null | components["schemas"]["EntitledClass"];
            /**
             * Format: int64
             * @description Days so far, or of the whole stay once discharged.
             */
            length_of_stay: number;
            origin: components["schemas"]["AdmissionOrigin"];
            /** Format: uuid */
            origin_visit_id?: string | null;
            room_name?: string | null;
            /**
             * @description Every bed of the stay, oldest first; filled when one admission is
             *     opened.
             */
            stays: components["schemas"]["BedStay"][];
            visit: components["schemas"]["Visit"];
        };
        AdmissionInput: {
            /** @description The working diagnosis on admission. */
            admission_diagnosis: string;
            /**
             * Format: uuid
             * @description Dokter penanggung jawab pelayanan (DPJP).
             */
            attending_id: string;
            /**
             * Format: uuid
             * @description A free bed; its room gives the ward and the care class.
             */
            bed_id: string;
            entitled_class?: null | components["schemas"]["EntitledClass"];
            note?: string | null;
            origin: components["schemas"]["AdmissionOrigin"];
            /**
             * Format: uuid
             * @description The emergency visit with the disposition "admitted", or the
             *     outpatient visit the doctor admitted from.
             */
            origin_visit_id?: string | null;
            /** Format: uuid */
            patient_id: string;
            payer?: components["schemas"]["Payer"];
        };
        /**
         * @description Where the patient came from.
         * @enum {string}
         */
        AdmissionOrigin: "emergency" | "outpatient" | "direct";
        /**
         * @description The age groups of the morbidity reports.
         * @enum {string}
         */
        AgeGroup: "d0_6" | "d7_28" | "d29_1y" | "y1_4" | "y5_14" | "y15_24" | "y25_44" | "y45_64" | "y65";
        /**
         * @description What the ages of a range are counted in.
         * @enum {string}
         */
        AgeUnit: "day" | "month" | "year";
        Allergy: {
            /** Format: uuid */
            id: string;
            reaction?: string | null;
            /** Format: date-time */
            recorded_at: string;
            severity?: null | components["schemas"]["AllergySeverity"];
            substance: string;
        };
        AllergyInput: {
            reaction?: string | null;
            severity?: null | components["schemas"]["AllergySeverity"];
            /** @description A drug, food or other substance, for example "Amoxicillin". */
            substance: string;
        };
        /** @enum {string} */
        AllergySeverity: "mild" | "moderate" | "severe";
        /** @enum {string} */
        Anaesthesia: "general" | "regional" | "local" | "sedation";
        AnnualLeaveBalance: {
            /** Format: int64 */
            approved: number;
            /** Format: int32 */
            entitlement: number;
            /** Format: int64 */
            pending: number;
            /** Format: int64 */
            remaining: number;
            /** Format: int32 */
            year: number;
        };
        /**
         * @description An answer to one checklist item.
         * @enum {string}
         */
        Answer: "yes" | "not_applicable";
        /** @description Susceptibility per organism: the first isolate of each patient. */
        Antibiogram: {
            /** Format: date */
            from: string;
            /**
             * Format: int64
             * @description Fewer isolates than this give no reliable percentage (CLSI M39).
             */
            minimum_isolates: number;
            organisms: components["schemas"]["AntibiogramOrganism"][];
            /** Format: date */
            to: string;
        };
        AntibiogramEntry: {
            antibiotic: string;
            /** Format: int64 */
            susceptible: number;
            /** Format: int64 */
            tested: number;
        };
        AntibiogramOrganism: {
            antibiotics: components["schemas"]["AntibiogramEntry"][];
            /** Format: int64 */
            isolates: number;
            organism: string;
        };
        /** @description One antibiotic against one organism. */
        AntibioticResult: {
            antibiotic: string;
            /** @description Minimum inhibitory concentration as reported ("<=0.25"). */
            mic?: string | null;
            result: components["schemas"]["Susceptibility"];
            /**
             * Format: int32
             * @description Zone of inhibition in millimetres.
             */
            zone_mm?: number | null;
        };
        AntreanSettings: {
            antrean_url?: string | null;
            /** @description False until the VClaim settings are saved. */
            available: boolean;
            enabled: boolean;
            has_user_key: boolean;
            has_ws_password: boolean;
            /**
             * @description The path under which Mobile JKN calls this facility; BPJS needs the
             *     full address (this server's public address and this path).
             */
            ws_path: string;
            /** @description The user name Mobile JKN signs in with. */
            ws_username?: string | null;
        };
        /** @description The user key and the password are kept when left empty. */
        AntreanSettingsInput: {
            antrean_url?: string | null;
            enabled: boolean;
            user_key?: string | null;
            ws_password?: string | null;
            ws_username?: string | null;
        };
        AplicaresClass: {
            care_class: components["schemas"]["CareClass"];
            /** @description The code sent to BPJS. */
            code: string;
            /** @description The code Rosela assumes when none is set. */
            default_code: string;
        };
        AplicaresClassInput: {
            care_class: components["schemas"]["CareClass"];
            /** @description Empty to go back to the default code. */
            code?: string | null;
        };
        AplicaresRoom: {
            /** Format: int64 */
            available: number;
            /** Format: int64 */
            capacity: number;
            care_class: components["schemas"]["CareClass"];
            class_code: string;
            code: string;
            is_active: boolean;
            last_error?: string | null;
            name: string;
            /** Format: uuid */
            room_id: string;
            /** Format: date-time */
            sent_at?: string | null;
            /** Format: int32 */
            sent_available?: number | null;
            /**
             * Format: int32
             * @description What BPJS was last told.
             */
            sent_capacity?: number | null;
            status?: null | components["schemas"]["AplicaresStatus"];
            unit_name: string;
        };
        AplicaresSettings: {
            aplicares_url?: string | null;
            /** @description False until the VClaim settings are saved. */
            available: boolean;
            classes: components["schemas"]["AplicaresClass"][];
            enabled: boolean;
            /** @description False when the VClaim user key is used. */
            has_user_key: boolean;
        };
        /** @description The user key is kept when left empty. */
        AplicaresSettingsInput: {
            aplicares_url?: string | null;
            classes?: components["schemas"]["AplicaresClassInput"][];
            enabled: boolean;
            user_key?: string | null;
        };
        /** @enum {string} */
        AplicaresStatus: "pending" | "sent" | "failed" | "deleted";
        /**
         * @description An arrival: an existing patient (`patient_id`) or one who cannot be
         *     identified yet (`unidentified`), exactly one of the two.
         */
        ArrivalInput: {
            arrival_mode: components["schemas"]["ArrivalMode"];
            brought_by?: string | null;
            case_kind: components["schemas"]["CaseKind"];
            chief_complaint: string;
            /** Format: uuid */
            patient_id?: string | null;
            /** @description BPJS for a JKN participant, who then needs a SEP. */
            payer?: components["schemas"]["Payer"];
            /**
             * Format: uuid
             * @description The doctor in charge, when already known.
             */
            practitioner_id?: string | null;
            referred_from?: string | null;
            unidentified?: null | components["schemas"]["UnidentifiedPatient"];
            /** Format: uuid */
            unit_id: string;
        };
        /**
         * @description How the patient reached the emergency department.
         * @enum {string}
         */
        ArrivalMode: "walk_in" | "ambulance" | "referral" | "police" | "other";
        Asset: {
            /** Format: date */
            acquired_on?: string | null;
            brand?: string | null;
            /** Format: date */
            calibration_due?: string | null;
            /** Format: int32 */
            calibration_months?: number | null;
            /** @description The facility's own grouping. */
            category?: string | null;
            condition: components["schemas"]["AssetCondition"];
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["AssetKind"];
            /** Format: date */
            maintenance_due?: string | null;
            /**
             * Format: int32
             * @description Months between two rounds of maintenance.
             */
            maintenance_months?: number | null;
            maker?: string | null;
            model?: string | null;
            name: string;
            note?: string | null;
            number: string;
            place?: string | null;
            price?: string | null;
            serial_no?: string | null;
            source: components["schemas"]["AssetSource"];
            status: components["schemas"]["AssetStatus"];
            /**
             * Format: int32
             * @description Days a set stays sterile, for instrument sets.
             */
            sterile_days?: number | null;
            /** Format: date */
            sterile_until?: string | null;
            /** Format: uuid */
            supplier_id?: string | null;
            supplier_name?: string | null;
            /**
             * Format: uuid
             * @description Where it is. Moving it later is a movement.
             */
            unit_id?: string | null;
            unit_name?: string | null;
            /** Format: date */
            warranty_until?: string | null;
        };
        /**
         * @description Its state.
         * @enum {string}
         */
        AssetCondition: "good" | "minor_damage" | "broken";
        AssetDetail: components["schemas"]["Asset"] & {
            movements: components["schemas"]["AssetMovement"][];
            work: components["schemas"]["AssetWork"][];
        };
        /** @description The body to add or change a piece. */
        AssetInput: {
            /** Format: date */
            acquired_on?: string | null;
            brand?: string | null;
            /** Format: date */
            calibration_due?: string | null;
            /** Format: int32 */
            calibration_months?: number | null;
            /** @description The facility's own grouping. */
            category?: string | null;
            condition: components["schemas"]["AssetCondition"];
            kind: components["schemas"]["AssetKind"];
            /** Format: date */
            maintenance_due?: string | null;
            /**
             * Format: int32
             * @description Months between two rounds of maintenance.
             */
            maintenance_months?: number | null;
            maker?: string | null;
            model?: string | null;
            name: string;
            note?: string | null;
            /** @description The number on its label. */
            number: string;
            place?: string | null;
            price?: string | null;
            serial_no?: string | null;
            source: components["schemas"]["AssetSource"];
            /**
             * Format: int32
             * @description Days a set stays sterile, for instrument sets.
             */
            sterile_days?: number | null;
            /** Format: uuid */
            supplier_id?: string | null;
            /**
             * Format: uuid
             * @description Where it is. Moving it later is a movement.
             */
            unit_id?: string | null;
            /** Format: date */
            warranty_until?: string | null;
        };
        /**
         * @description What sort of thing it is.
         * @enum {string}
         */
        AssetKind: "medical" | "instrument_set" | "office" | "computer" | "furniture" | "vehicle" | "building" | "other";
        AssetMovement: {
            borrower?: string | null;
            /** Format: date-time */
            created_at: string;
            /** Format: date */
            due_back?: string | null;
            kind: components["schemas"]["AssetMovementKind"];
            note?: string | null;
            place?: string | null;
            recorded_by: string;
            unit_name?: string | null;
        };
        AssetMovementInput: {
            /** @description Needed when it is lent. */
            borrower?: string | null;
            /** Format: date */
            due_back?: string | null;
            kind: components["schemas"]["AssetMovementKind"];
            /** @description Needed when it is retired. */
            note?: string | null;
            place?: string | null;
            /**
             * Format: uuid
             * @description The new unit for a move, or where it is put back.
             */
            unit_id?: string | null;
        };
        /**
         * @description What happened to its place.
         * @enum {string}
         */
        AssetMovementKind: "move" | "lend" | "return" | "retire";
        /**
         * @description How the facility got it.
         * @enum {string}
         */
        AssetSource: "purchase" | "grant" | "other";
        /**
         * @description Whether it is in use.
         * @enum {string}
         */
        AssetStatus: "in_use" | "stored" | "lent" | "retired";
        AssetWork: {
            /** Format: uuid */
            asset_id?: string | null;
            asset_number?: string | null;
            cost?: string | null;
            description: string;
            done_by?: string | null;
            /** Format: date-time */
            finished_at?: string | null;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["AssetWorkKind"];
            number: string;
            outside?: boolean | null;
            /** Format: date-time */
            requested_at: string;
            requested_by_name: string;
            result?: string | null;
            /** Format: date-time */
            started_at?: string | null;
            status: components["schemas"]["AssetWorkStatus"];
            /** @description The name of the piece, or what was named instead. */
            subject: string;
            unit_name?: string | null;
            urgent: boolean;
        };
        AssetWorkInput: {
            /**
             * Format: uuid
             * @description The piece, or `subject` for work without one.
             */
            asset_id?: string | null;
            description: string;
            kind: components["schemas"]["AssetWorkKind"];
            /** @description What needs work when it is not registered, such as a leaking roof. */
            subject?: string | null;
            /** Format: uuid */
            unit_id?: string | null;
            urgent?: boolean;
        };
        /**
         * @description Work on a piece.
         * @enum {string}
         */
        AssetWorkKind: "repair" | "maintenance" | "calibration" | "sterilization";
        /**
         * @description Where the work stands.
         * @enum {string}
         */
        AssetWorkStatus: "requested" | "in_progress" | "done" | "not_possible" | "cancelled";
        /** @description The next step of work. Finishing it needs who did it and the result. */
        AssetWorkUpdate: {
            condition?: null | components["schemas"]["AssetCondition"];
            cost?: string | null;
            done_by?: string | null;
            outside?: boolean;
            result?: string | null;
            status: components["schemas"]["AssetWorkStatus"];
        };
        Attendance: {
            /** Format: date-time */
            clock_in_at: string;
            /** Format: date-time */
            clock_out_at?: string | null;
            /** @description The reason of a correction by HR. */
            correction?: string | null;
            /** Format: date */
            day: string;
            /** Format: int32 */
            early_minutes: number;
            /** Format: uuid */
            employee_id: string;
            employee_name: string;
            /** Format: uuid */
            id: string;
            /** Format: int32 */
            late_minutes: number;
            note?: string | null;
            shift_code?: string | null;
            /** Format: uuid */
            shift_id?: string | null;
            source: components["schemas"]["ClockSource"];
        };
        AttendanceCorrection: {
            /** Format: date-time */
            clock_in_at: string;
            /** Format: date-time */
            clock_out_at: string;
            reason: string;
        };
        AttendanceRecap: {
            /** Format: date */
            from: string;
            month: string;
            rows: components["schemas"]["RecapRow"][];
            /**
             * Format: date
             * @description The last day counted: the end of the month, or today.
             */
            until: string;
        };
        AttendingInput: {
            /** Format: uuid */
            attending_id: string;
        };
        AuditEvent: {
            action: string;
            /** Format: uuid */
            actor_user_id?: string | null;
            actor_username?: string | null;
            details: unknown;
            /** Format: uuid */
            id: string;
            ip?: string | null;
            /** Format: date-time */
            occurred_at: string;
            outcome: string;
            reason?: string | null;
            request_id?: string | null;
            resource_id?: string | null;
            resource_type: string;
            /** Format: int64 */
            seq: number;
        };
        AuthorizeQuery: {
            client_id?: string | null;
            code_challenge?: string | null;
            code_challenge_method?: string | null;
            /**
             * Format: int64
             * @description Seconds since the user last signed in after which they sign in again.
             */
            max_age?: number | null;
            nonce?: string | null;
            /**
             * @description `none` asks for no sign-in page: an error comes back instead.
             *     `login` asks the user to sign in again, `consent` to be asked again.
             */
            prompt?: string | null;
            redirect_uri?: string | null;
            response_type?: string | null;
            scope?: string | null;
            state?: string | null;
        };
        BalanceRow: {
            /** Format: uuid */
            account_id: string;
            /** @description On the account's normal side. */
            balance: string;
            code: string;
            credit: string;
            debit: string;
            kind: components["schemas"]["AccountKind"];
            name: string;
        };
        BalanceSheet: {
            assets: components["schemas"]["BalanceRow"][];
            assets_total: string;
            equity: components["schemas"]["BalanceRow"][];
            liabilities: components["schemas"]["BalanceRow"][];
            /** @description Liabilities, equity and retained earnings: equal to the assets. */
            liabilities_and_equity_total: string;
            /**
             * @description Revenue less expense of all time up to the day, not yet closed into
             *     equity.
             */
            retained_earnings: string;
            /** Format: date */
            to: string;
        };
        /**
         * @description How a self-paying patient pays through the bank.
         * @enum {string}
         */
        BankMethod: "virtual_account" | "qris";
        BankPayment: {
            /** @example 409000.00 */
            amount: string;
            /** Format: date-time */
            checked_at?: string | null;
            /** Format: date-time */
            created_at: string;
            /** Format: date-time */
            expires_at: string;
            /** Format: uuid */
            id: string;
            /** Format: uuid */
            invoice_id: string;
            invoice_number: string;
            method: components["schemas"]["BankMethod"];
            /**
             * @description Paid at the bank, but the invoice total had changed: the cashier
             *     settles the difference.
             */
            mismatch: boolean;
            /** Format: date-time */
            paid_at?: string | null;
            patient_name: string;
            /** @description The QRIS payload to draw as a QR code. */
            qr_content?: string | null;
            reference: string;
            status: components["schemas"]["BankPaymentStatus"];
            virtual_account_no?: string | null;
            /** Format: uuid */
            visit_id: string;
        };
        BankPaymentInput: {
            /**
             * @description The total the cashier sees; refused when the invoice changed since.
             * @example 409000.00
             */
            expected_total: string;
            method: components["schemas"]["BankMethod"];
        };
        /** @enum {string} */
        BankPaymentStatus: "pending" | "paid" | "expired" | "cancelled";
        BankStatementLine: {
            /**
             * @description Positive for money in.
             * @example 409000.00
             */
            amount: string;
            bank_reference: string;
            /** Format: date-time */
            booked_at: string;
            description: string;
            /** Format: uuid */
            id: string;
            invoice_number?: string | null;
            /** Format: uuid */
            request_id?: string | null;
            request_reference?: string | null;
        };
        /** @description Counts of one facility, reported as ranges such as `"100-499"`. */
        BasicStatsPayload: {
            active_users_range: string;
            bed_count_range: string;
            enabled_modules: string[];
            /** Format: uuid */
            facility_ref: string;
            /** Format: uuid */
            installation_id: string;
            monthly_visits_range: string;
            rosela_version: string;
            /** Format: int32 */
            schema_version: number;
        };
        BatchQuantity: {
            /** Format: uuid */
            batch_id: string;
            /** @example 20 */
            quantity: string;
        };
        Bed: {
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            status: components["schemas"]["BedStatus"];
            /** Format: date-time */
            status_at: string;
        };
        /** @description Beds of a care class, without any patient data. */
        BedAvailability: {
            /** Format: int64 */
            available: number;
            /** Format: int64 */
            capacity: number;
            care_class: components["schemas"]["CareClass"];
            /** Format: int64 */
            occupied: number;
        };
        BedInput: {
            code: string;
        };
        BedOccupant: {
            /** Format: date-time */
            admitted_at: string;
            attending_name: string;
            /**
             * Format: int64
             * @description Days since admission, as counted for the length of stay.
             */
            length_of_stay: number;
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            payer: components["schemas"]["Payer"];
            sex: components["schemas"]["Sex"];
            /** Format: uuid */
            visit_id: string;
        };
        /** @enum {string} */
        BedStatus: "available" | "occupied" | "cleaning" | "maintenance";
        BedStay: {
            bed_code: string;
            /** Format: uuid */
            bed_id: string;
            care_class: components["schemas"]["CareClass"];
            /** Format: date-time */
            ended_at?: string | null;
            /** Format: uuid */
            id: string;
            moved_by_name: string;
            reason?: string | null;
            room_name: string;
            /** Format: date-time */
            started_at: string;
            unit_name: string;
        };
        BedTransferInput: {
            /**
             * Format: uuid
             * @description A free bed, in the same ward or another.
             */
            bed_id: string;
            reason: string;
        };
        /**
         * @description Cleaning to available, available or cleaning to maintenance,
         *     maintenance to available, or taking a free bed out of use.
         */
        BedUpdate: {
            is_active?: boolean | null;
            status?: null | components["schemas"]["BedStatus"];
        };
        /**
         * @description What a visit still waits for before the cashier can take payment.
         * @enum {string}
         */
        BillingWait: "examination" | "pharmacy";
        /** @description One bed on the board. */
        BoardBed: {
            bed_code: string;
            /** Format: uuid */
            bed_id: string;
            care_class: components["schemas"]["CareClass"];
            occupant?: null | components["schemas"]["BedOccupant"];
            room_code: string;
            /** Format: uuid */
            room_id: string;
            room_name: string;
            room_sex: components["schemas"]["RoomSex"];
            status: components["schemas"]["BedStatus"];
            /** Format: date-time */
            status_at: string;
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
        };
        BoardTicket: {
            /** @description "S. A." for Siti Aminah. */
            initials: string;
            queue_code: string;
        };
        /** @description One polyclinic on the queue display: numbers and initials only. */
        BoardUnit: {
            calling?: null | components["schemas"]["BoardTicket"];
            /** @description The next numbers, at most five. */
            next: components["schemas"]["BoardTicket"][];
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
            /** Format: int64 */
            waiting: number;
        };
        BookingInput: {
            anaesthesia: components["schemas"]["Anaesthesia"];
            /** Format: uuid */
            anaesthetist_id?: string | null;
            /**
             * Format: int32
             * @description ASA physical status 1 to 6.
             */
            asa_class?: number | null;
            /** @description The "E" suffix of an emergency operation. */
            asa_emergency?: boolean;
            diagnosis: string;
            /** Format: int32 */
            expected_minutes: number;
            note?: string | null;
            planned_procedure: string;
            /** Format: date-time */
            scheduled_at: string;
            /** Format: uuid */
            surgeon_id: string;
            /**
             * Format: uuid
             * @description The fee charged once the operation is completed.
             */
            tariff_id?: string | null;
            /** Format: uuid */
            theatre_id: string;
            urgency: components["schemas"]["Urgency"];
            /** Format: uuid */
            visit_id: string;
        };
        /** @enum {string} */
        BookingStatus: "scheduled" | "in_progress" | "completed" | "cancelled";
        /** @description An empty code removes the mapping. */
        BpjsCodeInput: {
            code?: string | null;
        };
        /**
         * @description BPJS gateway environment.
         * @enum {string}
         */
        BpjsEnvironment: "development" | "production";
        BpjsMapping: {
            code?: string | null;
            /** Format: uuid */
            id: string;
            name: string;
        };
        BpjsMappings: {
            /** @description Doctors with their BPJS doctor code (kode DPJP). */
            doctors: components["schemas"]["BpjsMapping"][];
            /** @description Polyclinics and emergency units with their BPJS polyclinic code. */
            units: components["schemas"]["BpjsMapping"][];
        };
        BpjsSettings: {
            configured: boolean;
            cons_id: string;
            enabled: boolean;
            environment?: null | components["schemas"]["BpjsEnvironment"];
            has_secret: boolean;
            has_user_key: boolean;
            /** @description The facility's BPJS code (kode PPK). */
            ppk_code: string;
            /** Format: date-time */
            updated_at?: string | null;
            vclaim_url: string;
        };
        /** @description The secret and user key are kept when left empty. */
        BpjsSettingsInput: {
            cons_id: string;
            enabled: boolean;
            environment: components["schemas"]["BpjsEnvironment"];
            ppk_code: string;
            secret?: string | null;
            user_key?: string | null;
            vclaim_url: string;
        };
        CallNext: {
            /** Format: uuid */
            practitioner_id?: string | null;
            /** Format: uuid */
            unit_id: string;
        };
        /**
         * @description Where the calls of a unit are said out loud.
         * @enum {string}
         */
        CallVoice: "devices" | "workstation" | "both";
        CancelBookingInput: {
            reason: string;
        };
        CancelOrderInput: {
            reason: string;
        };
        /**
         * @description The care class of a room (kelas perawatan).
         * @enum {string}
         */
        CareClass: "vvip" | "vip" | "class_1" | "class_2" | "class_3" | "icu" | "iccu" | "nicu" | "picu" | "hcu" | "isolation";
        /** @enum {string} */
        CareKind: "inpatient" | "outpatient";
        /**
         * @description A dietitian's note in the assessment, diagnosis, intervention and
         *     monitoring steps.
         */
        CareNote: {
            assessment: string;
            author_name: string;
            diagnosis: string;
            /** Format: uuid */
            id: string;
            intervention: string;
            monitoring?: string | null;
            /** Format: date-time */
            written_at: string;
        };
        CareNoteInput: {
            assessment: string;
            diagnosis: string;
            intervention: string;
            monitoring?: string | null;
        };
        /** @enum {string} */
        CaseKind: "trauma" | "non_trauma";
        /**
         * @description A new case, or a control visit for a case already known.
         * @enum {string}
         */
        CaseStatus: "new" | "old";
        CashAccountBalance: {
            /** Format: uuid */
            account_id: string;
            closing: string;
            code: string;
            name: string;
            opening: string;
        };
        CashCategory: {
            /** Format: uuid */
            account_id: string;
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["CashKind"];
            name: string;
        };
        CashCategoryInput: {
            /** Format: uuid */
            account_id: string;
            code: string;
            is_active?: boolean;
            /** @description Ignored when changing a category. */
            kind: components["schemas"]["CashKind"];
            name: string;
        };
        CashEntry: {
            /** Format: uuid */
            account_id?: string | null;
            account_name?: string | null;
            /** @example 150000.00 */
            amount: string;
            /** Format: uuid */
            category_id: string;
            category_name: string;
            /** Format: date-time */
            created_at: string;
            created_by_name: string;
            description: string;
            /** Format: date */
            entry_date: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["CashKind"];
            method: components["schemas"]["PayMethod"];
            number: string;
            party?: string | null;
            reference?: string | null;
            /** Format: uuid */
            request_id?: string | null;
            request_number?: string | null;
            void_reason?: string | null;
            /** Format: date-time */
            voided_at?: string | null;
        };
        CashEntryInput: {
            /**
             * Format: uuid
             * @description The cash account it went through. Left out, it is that of the method and counts for the cashier's drawer.
             */
            account_id?: string | null;
            /** @example 150000.00 */
            amount: string;
            /** Format: uuid */
            category_id: string;
            description: string;
            /**
             * Format: date
             * @description Today when left out.
             */
            entry_date?: string | null;
            method: components["schemas"]["PayMethod"];
            /** @description Who paid or was paid. */
            party?: string | null;
            reference?: string | null;
        };
        CashEntryVoid: {
            reason: string;
        };
        /**
         * @description The movement of cash: the opening plus what came in less what went out is
         *     the closing.
         */
        CashFlow: {
            accounts: components["schemas"]["CashAccountBalance"][];
            closing: string;
            /** Format: date */
            from: string;
            lines: components["schemas"]["CashFlowLine"][];
            money_in: string;
            money_out: string;
            opening: string;
            /** Format: date */
            to: string;
        };
        /** @description What came in from and went out to one account. */
        CashFlowLine: {
            /** Format: uuid */
            account_id: string;
            code: string;
            kind: components["schemas"]["AccountKind"];
            money_in: string;
            money_out: string;
            name: string;
        };
        CashierDay: {
            /** Format: date */
            date: string;
            entries: components["schemas"]["CashierEntry"][];
            /** @description Money received that day, by method (paid invoices only). */
            received: components["schemas"]["Received"][];
        };
        /** @description A visit of the day as the cashier sees it. */
        CashierEntry: {
            /** Format: uuid */
            invoice_id?: string | null;
            invoice_number?: string | null;
            invoice_status?: null | components["schemas"]["InvoiceStatus"];
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            payer: components["schemas"]["Payer"];
            prescription_status?: null | components["schemas"]["PrescriptionStatus"];
            queue_code: string;
            /** @example 409000.00 */
            total?: string | null;
            unit_name: string;
            /** Format: uuid */
            visit_id: string;
            visit_status: components["schemas"]["VisitStatus"];
            waiting_for?: null | components["schemas"]["BillingWait"];
        };
        /** @description A cashier's turn at the counter, from the opening cash to the count. */
        CashierShift: {
            /** Format: date-time */
            closed_at?: string | null;
            /** @example 150000.00 */
            counted_cash?: string | null;
            /**
             * @description The cash there should be: now for an open shift, at closing otherwise.
             * @example 150000.00
             */
            expected_cash: string;
            /** Format: uuid */
            id: string;
            note?: string | null;
            /** Format: date-time */
            opened_at: string;
            /** @example 150000.00 */
            opening_cash: string;
            sums: components["schemas"]["CashSum"][];
            user_name: string;
        };
        /** @enum {string} */
        CashKind: "income" | "expense";
        /** @description What came in and went out during a shift, by source and method. */
        CashSum: {
            /** @example 150000.00 */
            amount: string;
            /** Format: int64 */
            count: number;
            method: components["schemas"]["PaymentMethod"];
            /** @description `invoice`, `deposit` or `receivable`. */
            source: string;
        };
        ChecklistEntry: {
            answers: {
                [key: string]: components["schemas"]["Answer"];
            };
            note?: string | null;
            phase: components["schemas"]["ChecklistPhase"];
            /** Format: date-time */
            recorded_at: string;
            recorded_by_name: string;
        };
        ChecklistInput: {
            /** @description Every item of the phase, by its code. */
            answers: {
                [key: string]: components["schemas"]["Answer"];
            };
            note?: string | null;
            phase: components["schemas"]["ChecklistPhase"];
        };
        ChecklistItem: {
            code: string;
            /** @description Whether "not applicable" is an accepted answer. */
            may_not_apply: boolean;
        };
        /**
         * @description The three phases of the WHO Surgical Safety Checklist.
         * @enum {string}
         */
        ChecklistPhase: "sign_in" | "time_out" | "sign_out";
        ChecklistPhaseItems: {
            items: components["schemas"]["ChecklistItem"][];
            phase: components["schemas"]["ChecklistPhase"];
        };
        Claim: {
            /** Format: date */
            admitted_on: string;
            card_number: string;
            /**
             * Format: int32
             * @description Care class of the claim, 1 to 3.
             */
            care_class: number;
            care_kind: components["schemas"]["CareKind"];
            cbg_code?: string | null;
            cbg_description?: string | null;
            cbg_tariff?: string | null;
            /** @description ICD-10 codes, primary first. */
            diagnoses: string[];
            /**
             * Format: int32
             * @description E-Klaim's discharge status, 1 to 5.
             */
            discharge_status: number;
            /** Format: date */
            discharged_on: string;
            dpjp_name: string;
            /** Format: date-time */
            final_at?: string | null;
            /** Format: date-time */
            grouped_at?: string | null;
            /** Format: uuid */
            id: string;
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            /** @description ICD-9-CM codes. */
            procedures: string[];
            /** Format: date-time */
            sent_at?: string | null;
            sep_number: string;
            status: components["schemas"]["ClaimStatus"];
            tariffs: components["schemas"]["ClaimTariff"][];
            /** @description The hospital's charges (tarif rumah sakit). */
            total: string;
            /** Format: uuid */
            visit_id: string;
        };
        ClaimCandidate: {
            /**
             * Format: date
             * @description Day of discharge, or of the visit.
             */
            day: string;
            mrn: string;
            patient_name: string;
            sep_number: string;
            service: components["schemas"]["SepService"];
            /** Format: uuid */
            visit_id: string;
        };
        ClaimOverview: {
            candidates: components["schemas"]["ClaimCandidate"][];
            claims: components["schemas"]["Claim"][];
            /** Format: date */
            from: string;
            /** Format: date */
            to: string;
            totals: components["schemas"]["ClaimTotal"][];
        };
        ClaimPrepareInput: {
            /** Format: uuid */
            visit_id: string;
        };
        /** @enum {string} */
        ClaimStatus: "draft" | "grouped" | "final" | "sent";
        ClaimTariff: {
            amount: string;
            category: components["schemas"]["TariffCategory"];
        };
        ClaimTotal: {
            cbg_tariff: string;
            /** Format: int64 */
            count: number;
            status: components["schemas"]["ClaimStatus"];
            total: string;
        };
        ClassTariff: {
            amount?: string | null;
            care_class: components["schemas"]["CareClass"];
            /** Format: uuid */
            tariff_id?: string | null;
            tariff_name?: string | null;
        };
        ClassTariffInput: {
            /**
             * Format: uuid
             * @description The daily tariff of the class; empty to charge nothing for it.
             */
            tariff_id?: string | null;
        };
        /** @enum {string} */
        ClientKind: "browser" | "native";
        /**
         * @description Everything the examination screen shows. Opening it is recorded in the
         *     audit log.
         */
        ClinicalRecord: {
            allergies: components["schemas"]["Allergy"][];
            diagnoses: components["schemas"]["Diagnosis"][];
            /**
             * @description For an inpatient: the prescriptions written before the latest one,
             *     newest first.
             */
            earlier_prescriptions: components["schemas"]["Prescription"][];
            /** @description False once the visit is closed and the correction window has passed. */
            editable: boolean;
            /** @description Earlier finished visits, newest first. */
            history: components["schemas"]["HistoryVisit"][];
            /**
             * @description True for an inpatient stay: prescriptions go to the pharmacy one by
             *     one, and only the discharge ends the visit.
             */
            inpatient: boolean;
            notes: components["schemas"]["Note"][];
            patient: components["schemas"]["PatientSummary"];
            prescription?: null | components["schemas"]["Prescription"];
            procedures: components["schemas"]["Procedure"][];
            visit: components["schemas"]["Visit"];
            /** @description Newest first; the first is the current entry. */
            vitals: components["schemas"]["VitalSigns"][];
        };
        ClockInput: {
            note?: string | null;
            source: components["schemas"]["ClockSource"];
        };
        /** @enum {string} */
        ClockSource: "web" | "mobile";
        CloseInput: {
            /** Format: date */
            closed_to: string;
        };
        CloseShiftInput: {
            /** @example 150000.00 */
            counted_cash: string;
            note?: string | null;
        };
        /** @description A bill to a guarantor or BPJS for several receivables. */
        Collection: {
            /** @example 150000.00 */
            amount: string;
            /** Format: date-time */
            approved_at?: string | null;
            approved_by_name?: string | null;
            created_by_name: string;
            debtor: components["schemas"]["Debtor"];
            debtor_address?: string | null;
            debtor_name: string;
            /** Format: date */
            due_on: string;
            /** Format: uuid */
            guarantor_id?: string | null;
            /** Format: uuid */
            id: string;
            /** Format: date */
            issued_on: string;
            /** Format: int64 */
            items: number;
            note?: string | null;
            number: string;
            /** @example 150000.00 */
            settled: string;
            status: components["schemas"]["CollectionStatus"];
        };
        CollectionDecision: {
            /** @description Cancels the draft instead; its receivables can be billed again. */
            cancel?: boolean;
        };
        CollectionDetail: {
            collection: components["schemas"]["Collection"];
            /** @description The facility's text for the foot of bills. */
            invoice_note?: string | null;
            receivables: components["schemas"]["Receivable"][];
        };
        CollectionInput: {
            /** Format: date */
            due_on?: string | null;
            /**
             * Format: uuid
             * @description Empty for a bill to BPJS Kesehatan.
             */
            guarantor_id?: string | null;
            note?: string | null;
            receivable_ids: string[];
        };
        /** @description Payment of everything still open on a bill at once. */
        CollectionPaymentInput: {
            /**
             * @description What came in; it must be all that is open.
             * @example 150000.00
             */
            amount: string;
            method: components["schemas"]["MoneyMethod"];
            /** Format: date */
            paid_on?: string | null;
            reference?: string | null;
        };
        /** @enum {string} */
        CollectionStatus: "draft" | "approved" | "cancelled";
        ConnectionCheck: {
            detail?: string | null;
            ok: boolean;
            problem?: null | components["schemas"]["SubmissionProblem"];
        };
        ControlLetter: {
            /** Format: date-time */
            created_at: string;
            doctor_name: string;
            /** Format: uuid */
            id: string;
            number: string;
            /** Format: date */
            planned_date: string;
            sep_number: string;
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
            /** Format: uuid */
            visit_id: string;
        };
        ControlLetterInput: {
            /** Format: date */
            planned_date: string;
            /** Format: uuid */
            practitioner_id: string;
            /** Format: uuid */
            unit_id: string;
        };
        /** @description A request for a budget. */
        CostRequest: {
            /** @example 150000.00 */
            amount: string;
            /** @example 150000.00 */
            approved_amount?: string | null;
            /** Format: date-time */
            created_at: string;
            created_by_name: string;
            /** Format: date-time */
            decided_at?: string | null;
            decided_by_name?: string | null;
            decision_note?: string | null;
            /** Format: uuid */
            id: string;
            is_mine: boolean;
            /** Format: date */
            needed_on?: string | null;
            number: string;
            /** @description The cash book entry that paid it out. */
            paid_number?: string | null;
            purpose: string;
            reason?: string | null;
            status: components["schemas"]["CostRequestStatus"];
            /** Format: uuid */
            unit_id?: string | null;
            unit_name?: string | null;
            urgency: components["schemas"]["CostUrgency"];
        };
        CostRequestDecision: {
            /**
             * @description At most what was asked for; all of it when left out.
             * @example 150000.00
             */
            amount?: string | null;
            approve: boolean;
            /** @description Required when refusing. */
            note?: string | null;
        };
        CostRequestDetail: {
            lines: components["schemas"]["CostRequestLine"][];
            request: components["schemas"]["CostRequest"];
        };
        CostRequestInput: {
            lines?: components["schemas"]["CostRequestLineInput"][];
            /** Format: date */
            needed_on?: string | null;
            purpose: string;
            /** @description What it brings or why it is needed. */
            reason?: string | null;
            /** Format: uuid */
            unit_id?: string | null;
            urgency: components["schemas"]["CostUrgency"];
        };
        CostRequestLine: {
            /** @example 150000.00 */
            amount: string;
            description: string;
            /** @example 150000.00 */
            quantity: string;
            unit?: string | null;
            /** @example 150000.00 */
            unit_price: string;
        };
        CostRequestLineInput: {
            description: string;
            /** @example 150000.00 */
            quantity: string;
            unit?: string | null;
            /** @example 150000.00 */
            unit_price: string;
        };
        /** @description Pays out an approved request through the cash book. */
        CostRequestPayment: {
            /** Format: uuid */
            account_id?: string | null;
            /** Format: uuid */
            category_id: string;
            method: components["schemas"]["PayMethod"];
            /** Format: date */
            paid_on?: string | null;
            reference?: string | null;
        };
        /** @enum {string} */
        CostRequestStatus: "submitted" | "approved" | "rejected" | "paid" | "cancelled";
        /** @enum {string} */
        CostUrgency: "normal" | "urgent" | "emergency";
        Count: {
            /** Format: int64 */
            count: number;
            key: string;
            label?: string | null;
        };
        CountItemInput: {
            /** Format: uuid */
            batch_id: string;
            /**
             * @description What is on the shelf.
             * @example 38
             */
            counted_qty: string;
            /** @description Required when the count differs from the system. */
            reason?: string | null;
        };
        /** @description Someone owed money who is not a supplier of goods. */
        Creditor: {
            address?: string | null;
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
            phone?: string | null;
        };
        CreditorInput: {
            address?: string | null;
            code: string;
            is_active?: boolean;
            name: string;
            phone?: string | null;
        };
        /** @description The shift of the signed-in user, if one is open. */
        CurrentCashierShift: {
            shift?: null | components["schemas"]["CashierShift"];
        };
        DayCount: {
            /** Format: int64 */
            cancelled: number;
            /** Format: date */
            day: string;
            /** Format: int64 */
            visits: number;
        };
        /** @enum {string} */
        Debtor: "patient" | "guarantor" | "bpjs" | "person";
        /** @description One time a deposit went up or down. */
        Deposit: {
            /**
             * @description Below zero when the deposit shrank.
             * @example 150000.00
             */
            amount: string;
            /** Format: date-time */
            created_at: string;
            created_by_name: string;
            /** Format: uuid */
            id: string;
            invoice_number?: string | null;
            kind: components["schemas"]["DepositKind"];
            method?: null | components["schemas"]["MoneyMethod"];
            mrn: string;
            note?: string | null;
            number: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            reference?: string | null;
        };
        DepositBalance: {
            /** @example 150000.00 */
            balance: string;
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
        };
        DepositInput: {
            /** @example 150000.00 */
            amount: string;
            method: components["schemas"]["MoneyMethod"];
            note?: string | null;
            /** @description The approval code of the EDC terminal or the transfer reference. */
            reference?: string | null;
            /** @description Gives money back instead of taking it. */
            refund?: boolean;
        };
        /** @enum {string} */
        DepositKind: "received" | "refunded" | "applied" | "returned";
        Device: {
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["DeviceKind"];
            /** Format: date-time */
            last_seen_at?: string | null;
            mode: components["schemas"]["DeviceMode"];
            name: string;
            /** Format: date-time */
            paired_at?: string | null;
            /** Format: date-time */
            pairing_expires_at?: string | null;
            /** @description `waiting` for a pairing code to be used, `paired`, or `revoked`. */
            status: string;
            /** @description The units the device serves. Empty: every unit of the facility. */
            units: components["schemas"]["DeviceUnit"][];
        };
        /** @enum {string} */
        DeviceKind: "kiosk" | "queue_display";
        /**
         * @description What a queue display does with a call. A kiosk always uses `display_voice`.
         * @enum {string}
         */
        DeviceMode: "display_voice" | "display_only" | "voice_only";
        DevicePaired: {
            device: components["schemas"]["DeviceSelf"];
            /** @description Kept by the device and sent as `Authorization: Device <token>`. */
            device_token: string;
        };
        DevicePairing: {
            device: components["schemas"]["Device"];
            /** Format: date-time */
            expires_at: string;
            /** @description Type this code on the device within 15 minutes. Shown once. */
            pairing_code: string;
        };
        /** @description Where a device stands and what it does there. */
        DevicePlacement: {
            mode: components["schemas"]["DeviceMode"];
            /** @description The units it serves. Empty: every unit. */
            unit_ids: string[];
        };
        DeviceSelf: {
            /** Format: uuid */
            facility_id: string;
            facility_name: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["DeviceKind"];
            mode: components["schemas"]["DeviceMode"];
            name: string;
            /** @description The units the device serves. Empty: every unit of the facility. */
            unit_ids: string[];
        };
        /** @description A unit a device serves. */
        DeviceUnit: {
            /** Format: uuid */
            id: string;
            name: string;
        };
        Diagnosis: {
            case_status: components["schemas"]["CaseStatus"];
            code: string;
            code_version: string;
            display: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["DiagnosisKind"];
            /** Format: date-time */
            recorded_at: string;
            /** Format: date-time */
            removed_at?: string | null;
            removed_reason?: string | null;
        };
        DiagnosisInput: {
            case_status?: components["schemas"]["CaseStatus"];
            /** @description An ICD-10 code of the active version, for example "I10". */
            code: string;
            kind: components["schemas"]["DiagnosisKind"];
        };
        /** @enum {string} */
        DiagnosisKind: "primary" | "secondary";
        Diet: {
            code: string;
            description?: string | null;
            /** Format: int32 */
            energy_kcal?: number | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["DietKind"];
            name: string;
        };
        DietInput: {
            /** @description Ignored when changing a diet. */
            code: string;
            description?: string | null;
            /** Format: int32 */
            energy_kcal?: number | null;
            is_active?: boolean;
            kind: components["schemas"]["DietKind"];
            name: string;
        };
        /** @enum {string} */
        DietKind: "regular" | "soft" | "liquid" | "therapeutic" | "nil_by_mouth";
        DietOrder: {
            /** Format: uuid */
            diet_id: string;
            diet_kind: components["schemas"]["DietKind"];
            diet_name: string;
            /** Format: uuid */
            id: string;
            note?: string | null;
            /** Format: date-time */
            ordered_at: string;
            ordered_by_name: string;
            restrictions?: string | null;
            starts_meal: components["schemas"]["Meal"];
            /** Format: date */
            starts_on: string;
        };
        DietOrderInput: {
            /** Format: uuid */
            diet_id: string;
            note?: string | null;
            /** @description Allergies, dislikes and anything else the kitchen must know. */
            restrictions?: string | null;
            /** @description The first meal of that day. */
            starts_meal: components["schemas"]["Meal"];
            /**
             * Format: date
             * @description The first day of the diet; today or later.
             */
            starts_on: string;
        };
        Discharge: {
            condition: components["schemas"]["DischargeCondition"];
            /** Format: date-time */
            discharged_at: string;
            discharged_by_name?: string | null;
            follow_up?: string | null;
            hospital_course?: string | null;
            instructions?: string | null;
            kind: components["schemas"]["DischargeKind"];
            reason?: string | null;
            referred_to?: string | null;
            /** Format: date-time */
            time_of_death?: string | null;
        };
        /**
         * @description The patient's state at discharge (keadaan keluar).
         * @enum {string}
         */
        DischargeCondition: "recovered" | "improved" | "not_improved" | "died";
        DischargeInput: {
            condition: components["schemas"]["DischargeCondition"];
            /** @description The follow-up visit, for example the polyclinic and date. */
            follow_up?: string | null;
            /** @description The course of the stay (ringkasan perawatan). */
            hospital_course: string;
            /** @description Instructions for the patient at home. */
            instructions?: string | null;
            kind: components["schemas"]["DischargeKind"];
            /** @description Why the patient was referred or left against advice. */
            reason?: string | null;
            /** @description The facility, for a referral. */
            referred_to?: string | null;
            /** Format: date-time */
            time_of_death?: string | null;
        };
        /**
         * @description How the patient left (cara keluar).
         * @enum {string}
         */
        DischargeKind: "on_advice" | "against_advice" | "referred" | "absconded" | "died";
        Dispense: {
            counselled: boolean;
            /** Format: date-time */
            dispensed_at: string;
            dispenser_name: string;
            items: components["schemas"]["DispensedItem"][];
            note?: string | null;
            received_by: string;
            receiver_relation: components["schemas"]["ReceiverRelation"];
        };
        DispensedBatch: {
            batch_no: string;
            /** Format: date */
            expiry_date: string;
            /** @example 10 */
            quantity: string;
        };
        DispensedItem: {
            /** @description The batches it was taken from, when the facility keeps stock. */
            batches: components["schemas"]["DispensedBatch"][];
            drug_name: string;
            /** Format: uuid */
            prescription_item_id: string;
            /** @example 10 */
            quantity: string;
            short_reason?: string | null;
            unit: string;
            /** @example 350.00 */
            unit_price: string;
        };
        DispenseInput: {
            /** @description Drug information (PIO) was given; required. */
            counselled: boolean;
            /** @description Every item of the prescription, once. */
            items: components["schemas"]["DispenseItemInput"][];
            note?: string | null;
            received_by: string;
            receiver_relation: components["schemas"]["ReceiverRelation"];
        };
        /** @description One item handed over. Less than prescribed needs a reason. */
        DispenseItemInput: {
            /** Format: uuid */
            prescription_item_id: string;
            /** @example 10 */
            quantity: string;
            short_reason?: string | null;
        };
        /**
         * @description How an emergency visit ends.
         * @enum {string}
         */
        Disposition: "discharged" | "admitted" | "referred" | "against_advice" | "left_unseen" | "died" | "dead_on_arrival";
        DispositionInput: {
            /** @description Ward for an admission, facility for a referral. */
            destination?: string | null;
            disposition: components["schemas"]["Disposition"];
            note?: string | null;
            /**
             * Format: uuid
             * @description The doctor in charge; required when the visit has none and the
             *     patient was seen.
             */
            practitioner_id?: string | null;
            /** @description Why the patient was referred or left against advice. */
            reason?: string | null;
            /** Format: date-time */
            time_of_death?: string | null;
        };
        Drug: {
            code: string;
            form: components["schemas"]["DrugForm"];
            generic_name?: string | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kfa_code?: string | null;
            /**
             * @description Below this quantity, across all stores, the drug shows as low.
             * @example 100
             */
            min_stock: string;
            name: string;
            /** @example 1500.00 */
            price: string;
            strength?: string | null;
            unit: string;
        };
        /** @enum {string} */
        DrugForm: "tablet" | "capsule" | "syrup" | "suspension" | "injection" | "infusion" | "cream" | "ointment" | "drops" | "inhaler" | "suppository" | "powder" | "other";
        DrugInput: {
            code: string;
            form: components["schemas"]["DrugForm"];
            generic_name?: string | null;
            is_active?: boolean;
            kfa_code?: string | null;
            /** @example 100 */
            min_stock?: string | null;
            name: string;
            /** @example 1500.00 */
            price: string;
            strength?: string | null;
            unit: string;
        };
        DrugPrice: {
            /**
             * @description Usable stock in the store that serves the outpatient pharmacy; left
             *     out while the facility keeps no stock.
             * @example 120
             */
            available?: string | null;
            /** Format: uuid */
            drug_id: string;
            /** @example 350.00 */
            price: string;
            unit: string;
        };
        /** @enum {string} */
        Education: "none" | "primary" | "junior_high" | "senior_high" | "diploma" | "bachelor" | "master" | "doctorate";
        EklaimSettings: {
            coder_nik: string;
            configured: boolean;
            enabled: boolean;
            has_key: boolean;
            tariff_code: string;
            /** Format: date-time */
            updated_at?: string | null;
            url: string;
        };
        EklaimSettingsInput: {
            coder_nik: string;
            enabled: boolean;
            /**
             * @description The encryption key of E-Klaim (64 hex characters); empty keeps the
             *     stored key.
             */
            encryption_key?: string | null;
            tariff_code: string;
            /**
             * @description The web service of the hospital's E-Klaim, for example
             *     `http://eklaim.local/E-Klaim/ws.php`.
             */
            url: string;
        };
        EmergencyVisit: {
            arrival_mode: components["schemas"]["ArrivalMode"];
            /** Format: date-time */
            arrived_at: string;
            brought_by?: string | null;
            case_kind: components["schemas"]["CaseKind"];
            chief_complaint: string;
            destination?: string | null;
            disposition?: null | components["schemas"]["Disposition"];
            /** Format: date-time */
            disposition_at?: string | null;
            disposition_by_name?: string | null;
            disposition_note?: string | null;
            disposition_reason?: string | null;
            /** @description True when the target passed and no doctor started the examination. */
            overdue: boolean;
            referred_from?: string | null;
            /**
             * Format: int64
             * @description Minutes within which a doctor should see the patient, from the
             *     triage level.
             */
            target_minutes?: number | null;
            /** Format: date-time */
            time_of_death?: string | null;
            /** Format: int32 */
            triage_level?: number | null;
            /** Format: date-time */
            triaged_at?: string | null;
            /** @description Every triage, newest first; filled when one visit is opened. */
            triages: components["schemas"]["Triage"][];
            /** @description True when the patient was registered without identity. */
            unidentified: boolean;
            visit: components["schemas"]["Visit"];
        };
        Employee: {
            employee_number: string;
            /** Format: uuid */
            facility_id: string;
            full_name: string;
            /** Format: uuid */
            id: string;
            /** @description SATUSEHAT practitioner ID. */
            ihs_number?: string | null;
            is_active: boolean;
            nik?: string | null;
            practitioner_kind?: null | components["schemas"]["PractitionerKind"];
            profession: string;
        };
        EmployeeUpdate: {
            full_name: string;
            ihs_number?: string | null;
            is_active: boolean;
            nik?: string | null;
            practitioner_kind?: null | components["schemas"]["PractitionerKind"];
            profession: string;
        };
        /**
         * @description The class a BPJS participant is entitled to (hak kelas).
         * @enum {string}
         */
        EntitledClass: "class_1" | "class_2" | "class_3";
        ErrorBody: {
            error: components["schemas"]["ErrorDetail"];
        };
        ErrorDetail: {
            /** @description Stable machine-readable code, for example `auth.invalid_credentials`. */
            code: string;
            message: string;
            params: {
                [key: string]: string;
            };
        };
        Facility: {
            /** @description The letterhead of what the facility gives out. */
            address?: string | null;
            code: string;
            /** Format: date-time */
            created_at: string;
            email?: string | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["FacilityKind"];
            name: string;
            phone?: string | null;
            province?: string | null;
            regency?: string | null;
            time_zone: components["schemas"]["FacilityTimeZone"];
        };
        /** @description Name and letterhead of a facility. */
        FacilityIdentity: {
            address?: string | null;
            email?: string | null;
            name: string;
            phone?: string | null;
            province?: string | null;
            regency?: string | null;
        };
        /**
         * @description Kind of health facility. Hospital classes follow the A to D grading.
         * @enum {string}
         */
        FacilityKind: "clinic" | "hospital_a" | "hospital_b" | "hospital_c" | "hospital_d" | "other";
        FacilityRegistrationPayload: {
            contact_email?: string | null;
            facility_kind: string;
            facility_name: string;
            /**
             * Format: uuid
             * @description Stands for the facility without revealing its id, see [`facility_ref`].
             */
            facility_ref: string;
            /** Format: uuid */
            installation_id: string;
            province?: string | null;
            public_listing: boolean;
            regency?: string | null;
            /** Format: int32 */
            schema_version: number;
        };
        /**
         * @description The facility's clock: it decides which day a visit belongs to and
         *     which weekday's practice schedules apply.
         * @enum {string}
         */
        FacilityTimeZone: "wib" | "wita" | "wit";
        FacilityTimeZoneInput: {
            time_zone: components["schemas"]["FacilityTimeZone"];
        };
        FacilityUser: {
            /** Format: date-time */
            created_at: string;
            display_name: string;
            /**
             * Format: uuid
             * @description The employee record this account is in this facility, if any: the
             *     author of notes and the owner of the mobile round list.
             */
            employee_id?: string | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            /** Format: date-time */
            last_login_at?: string | null;
            mfa_enabled: boolean;
            must_change_password: boolean;
            /** @description Roles held in this facility. */
            role_ids: string[];
            username: string;
        };
        /** @description A share of a paid invoice line that belongs to a person. */
        Fee: {
            /**
             * @description Below zero for one taken back after its invoice was voided.
             * @example 150000.00
             */
            amount: string;
            description: string;
            /**
             * Format: uuid
             * @description None until someone is named.
             */
            employee_id?: string | null;
            employee_name?: string | null;
            /**
             * Format: date
             * @description The day the invoice was paid.
             */
            fee_date: string;
            /** Format: uuid */
            id: string;
            invoice_number: string;
            /** @example 150000.00 */
            line_amount: string;
            mrn: string;
            part: components["schemas"]["FeePart"];
            patient_name: string;
            payer: components["schemas"]["Payer"];
            payment_number?: string | null;
            /** @example 150000.00 */
            quantity: string;
            unit_name: string;
        };
        FeeAssignInput: {
            /** Format: uuid */
            employee_id: string;
        };
        /** @description What one person earned in a period. */
        FeeEarned: {
            /** @example 150000.00 */
            anaesthetist: string;
            /** @example 150000.00 */
            doctor: string;
            /**
             * Format: uuid
             * @description None for the shares that name nobody.
             */
            employee_id?: string | null;
            employee_name?: string | null;
            /** @example 150000.00 */
            nurse: string;
            /** @example 150000.00 */
            referral: string;
            /** @example 150000.00 */
            total: string;
            /** @example 150000.00 */
            unpaid: string;
        };
        /**
         * @description Who or what a share of a tariff is for.
         * @enum {string}
         */
        FeePart: "facility" | "doctor" | "nurse" | "anaesthetist" | "referral" | "consumables" | "management" | "partner";
        FeePayment: {
            account_name?: string | null;
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            employee_id: string;
            employee_name: string;
            /** @example 150000.00 */
            gross: string;
            /** Format: uuid */
            id: string;
            method: components["schemas"]["PayMethod"];
            /** @example 150000.00 */
            net: string;
            note?: string | null;
            number: string;
            paid_by_name: string;
            /** Format: date */
            paid_on: string;
            /** Format: date */
            period_from: string;
            /** Format: date */
            period_to: string;
            reference?: string | null;
            /** @example 150000.00 */
            tax: string;
            void_reason?: string | null;
            /** Format: date-time */
            voided_at?: string | null;
        };
        FeePaymentDetail: {
            fees: components["schemas"]["Fee"][];
            payment: components["schemas"]["FeePayment"];
        };
        /** @description Pays what a person earned in a period and has not been paid yet. */
        FeePaymentInput: {
            /**
             * Format: uuid
             * @description The cash account it goes through; that of the method when left out.
             */
            account_id?: string | null;
            /** Format: uuid */
            employee_id: string;
            /**
             * @description The unpaid total that was shown; nothing is paid when it changed.
             * @example 150000.00
             */
            expected_gross: string;
            method: components["schemas"]["PayMethod"];
            note?: string | null;
            /**
             * Format: date
             * @description Today when left out.
             */
            paid_on?: string | null;
            /** Format: date */
            period_from: string;
            /** Format: date */
            period_to: string;
            /** @description Required for a transfer. */
            reference?: string | null;
            /**
             * @description Income tax the facility keeps back.
             * @example 150000.00
             */
            tax?: string | null;
        };
        FeePaymentVoid: {
            reason: string;
        };
        FhirClient: {
            client_id: string;
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /** @description Whether Patient carries the patient's telephone and address. */
            include_contact: boolean;
            is_active: boolean;
            /** Format: date-time */
            last_used_at?: string | null;
            name: string;
            purpose: string;
            /** @description The FHIR resource types the party may read. */
            resource_types: string[];
        };
        FhirClientInput: {
            client_id: string;
            include_contact?: boolean;
            name: string;
            purpose: string;
            resource_types: string[];
        };
        /** @description A client with its secret, which is shown only in this answer. */
        FhirClientSecret: {
            client: components["schemas"]["FhirClient"];
            client_secret: string;
        };
        FhirClientUpdate: {
            include_contact?: boolean;
            is_active: boolean;
            name: string;
            purpose: string;
            resource_types: string[];
        };
        FhirTokenRequest: {
            client_id?: string | null;
            client_secret?: string | null;
            grant_type: string;
            scope?: string | null;
        };
        FhirTokenResponse: {
            access_token: string;
            /** Format: int64 */
            expires_in: number;
            /** @description What the token may read, as SMART system scopes. */
            scope: string;
            token_type: string;
        };
        FinanceStatus: {
            /** Format: date */
            closed_to?: string | null;
            has_accounts: boolean;
            /** @description Invoices not journalised yet, and why. */
            pending: components["schemas"]["PendingPosting"][];
        };
        FollowUp: {
            author_name: string;
            /** Format: date-time */
            created_at: string;
            note: string;
        };
        FollowUpInput: {
            /** @description Closes the incident with this note. */
            close?: boolean;
            note: string;
        };
        FormAnswerError: {
            code: string;
            item: string;
        };
        /**
         * @description Answers by item: true or false, a value of an option, a list of those,
         *     a number, text or a date (`YYYY-MM-DD`).
         */
        FormAnswers: {
            answers: {
                [key: string]: unknown;
            };
        };
        /**
         * @description Whom the form is meant for. Outside it the form can still be filled;
         *     the result says that it was.
         */
        FormApplies: {
            /**
             * Format: int32
             * @description The first age, in months, that is too old.
             */
            below_age_months?: number | null;
            /** Format: int32 */
            min_age_months?: number | null;
            sex?: string | null;
        };
        /**
         * @description Who may fill a form.
         * @enum {string}
         */
        FormAuthor: "staff" | "doctor";
        /** @description What a range of a score means; both ends belong to it. */
        FormBand: {
            advice?: string | null;
            label: string;
            level: components["schemas"]["FormLevel"];
            /** Format: int32 */
            max?: number | null;
            /** Format: int32 */
            min?: number | null;
        };
        /** @enum {string} */
        FormCategory: "screening" | "assessment" | "monitoring" | "examination" | "perioperative" | "criteria" | "care" | "consent" | "letter" | "incident" | "audit" | "surveillance" | "sanitation";
        /** @description What answers come to, without saving them. */
        FormCheck: {
            /** @description The answers as they would be saved, with calculated ones. */
            answers: {
                [key: string]: unknown;
            };
            /**
             * @description The questions that apply, given the answers so far. Empty when an
             *     answer is invalid.
             */
            asked: string[];
            /** @description Answers that cannot be saved. */
            invalid: components["schemas"]["FormAnswerError"][];
            /** @description Required questions still open. */
            missing: string[];
            result?: null | components["schemas"]["FormResult"];
        };
        FormCorrection: {
            answers: {
                [key: string]: unknown;
            };
            /**
             * Format: date-time
             * @description When it was observed; unchanged by default.
             */
            observed_at?: string | null;
            reason: string;
            /** @description Who signed besides the author, for forms with `signers`. */
            signatures?: components["schemas"]["FormSignature"][];
        };
        FormDefinition: {
            /** @description Every rule that holds is shown. */
            alerts?: components["schemas"]["FormRule"][];
            applies?: null | components["schemas"]["FormApplies"];
            author?: components["schemas"]["FormAuthor"];
            category: components["schemas"]["FormCategory"];
            code: string;
            /**
             * @description The first rule that holds is the conclusion. Without one, the first
             *     score's band is.
             */
            conclusions?: components["schemas"]["FormRule"][];
            description?: string | null;
            /** @description Groups the form in lists: "Gizi", "Kanker". */
            group: string;
            letter?: null | components["schemas"]["FormLetter"];
            /** @description The wording belongs to someone else, so the form takes scores only. */
            licensed?: boolean;
            /**
             * @description Rates over many records, such as compliance or infections per 1,000
             *     device days.
             */
            measures?: components["schemas"]["FormMeasure"][];
            scope?: components["schemas"]["FormScope"];
            scores?: components["schemas"]["FormScore"][];
            sections: components["schemas"]["FormSection"][];
            /**
             * @description Filled again and again during a visit; the visit shows the records
             *     as one table over time.
             */
            series?: boolean;
            /** @description Who signs besides the author. */
            signers?: components["schemas"]["FormSigner"][];
            sources: components["schemas"]["FormSource"][];
            title: string;
        };
        /** @description A record in a list. */
        FormEntry: {
            author_name: string;
            author_profession?: string | null;
            category: components["schemas"]["FormCategory"];
            /** Format: date-time */
            created_at: string;
            form: string;
            /** Format: uuid */
            id: string;
            is_mine: boolean;
            level?: null | components["schemas"]["FormLevel"];
            /** Format: date-time */
            observed_at: string;
            /**
             * @description The conclusion; empty while a draft is incomplete, and for a form
             *     that only records what was found.
             */
            outcome?: string | null;
            /**
             * Format: uuid
             * @description A later record corrects this one.
             */
            replaced_by?: string | null;
            /** @description Its form is filled again and again during a visit. */
            series: boolean;
            /** Format: date-time */
            signed_at?: string | null;
            status: components["schemas"]["FormStatus"];
            title: string;
            /** Format: uuid */
            visit_id: string;
        };
        /** @enum {string} */
        FormFormula: "bmi" | "pack_years" | "sum" | "difference" | "mean_pressure";
        FormInput: {
            answers: {
                [key: string]: unknown;
            };
            /** @description Code of the form. */
            form: string;
            /**
             * Format: date-time
             * @description When it was observed; now by default.
             */
            observed_at?: string | null;
            /** @description Signs at once; otherwise the record stays a draft. */
            sign?: boolean;
            /** @description Who signed besides the author, for forms with `signers`. */
            signatures?: components["schemas"]["FormSignature"][];
        };
        FormItem: {
            /** @description In a series: added up for each day. */
            daily_total?: boolean;
            /**
             * Format: int32
             * @description Digits after the decimal separator; whole numbers by default.
             */
            decimals?: number;
            formula?: null | components["schemas"]["FormFormula"];
            /** @description The answers a formula works on, in its order. */
            from?: string[];
            hint?: string | null;
            id: string;
            kind: components["schemas"]["FormItemKind"];
            label: string;
            /** Format: double */
            max?: number | null;
            /** Format: double */
            min?: number | null;
            /** @description Questions may be left open. */
            optional?: boolean;
            options?: components["schemas"]["FormOption"][];
            /**
             * @description The facility's list to pick from: phrases for `phrases`, templates
             *     for `long_text`.
             */
            phrases?: string | null;
            /** @description The first that holds gives the points. */
            points?: components["schemas"]["FormPoints"][];
            /** @description Asked only when this holds. */
            show_if?: Record<string, never> | null;
            unit?: string | null;
            /** @description The vital sign that fills the answer at first (`weight`, `systolic`). */
            vital?: string | null;
        };
        /** @enum {string} */
        FormItemKind: "yes_no" | "choice" | "multi" | "number" | "text" | "long_text" | "phrases" | "date" | "calculated";
        /** @description A letter or a form to agree to, as people read it. */
        FormLetter: {
            /**
             * @description The code in the number of a letter (`0012/SKS/XII/2026`). Without
             *     one the text has no number.
             */
            number_code?: string | null;
            paragraphs: components["schemas"]["FormParagraph"][];
        };
        /**
         * @description How much attention a result needs.
         * @enum {string}
         */
        FormLevel: "normal" | "low" | "moderate" | "high" | "critical";
        /**
         * @description `count` over `of`, times `per`. A number counts as it is. A question
         *     answered yes counts one; in `of` so does one answered no, and one that
         *     does not apply counts nowhere.
         */
        FormMeasure: {
            count: string[];
            id: string;
            label: string;
            of: string[];
            /** Format: int32 */
            per: number;
            unit: string;
        };
        FormOption: {
            label: string;
            /** Format: int32 */
            score?: number | null;
            value: string;
        };
        FormOutcome: {
            advice?: string | null;
            label: string;
            level: components["schemas"]["FormLevel"];
        };
        /** @description Text with `{places}` for answers and for facts such as `{patient.name}`. */
        FormParagraph: {
            text: string;
            /**
             * @description Left out unless this holds. A paragraph whose answers are all open is
             *     left out as well.
             */
            when?: Record<string, never> | null;
        };
        /** @description Points of a number, yes/no answer or anything a condition can test. */
        FormPoints: {
            /** Format: int32 */
            score: number;
            when: Record<string, never>;
        };
        FormRecap: {
            form: string;
            level?: null | components["schemas"]["FormLevel"];
            /** Format: int64 */
            patients: number;
            /** Format: int64 */
            records: number;
            title: string;
        };
        /** @description A record with the form it was filled with. */
        FormRecord: components["schemas"]["FormEntry"] & {
            /**
             * Format: int32
             * @description Age in months on the day of the visit, as scoring uses it.
             */
            age_months: number;
            answers: {
                [key: string]: unknown;
            };
            /** @description The questions that applied. */
            asked: string[];
            correction_reason?: string | null;
            definition: components["schemas"]["FormDefinition"];
            /** @description The viewer may still change, correct or void it. */
            editable: boolean;
            /** @description The text of a letter or consent, filled in; empty for other forms. */
            letter: string[];
            /** @description Number of a letter, given when it is signed. */
            number?: string | null;
            patient: components["schemas"]["PatientSummary"];
            /** Format: uuid */
            replaces?: string | null;
            result: components["schemas"]["FormResult"];
            signatures: components["schemas"]["FormSignature"][];
            unit_name: string;
            /** Format: date */
            visit_date: string;
            void_reason?: string | null;
            /** Format: date-time */
            voided_at?: string | null;
            voided_by_name?: string | null;
        };
        /** @description Signed forms of a period: how many at each level, and the records. */
        FormRegister: {
            /** Format: date */
            from: string;
            /** @description The newest records, at most 2000; `total` counts them all. */
            items: components["schemas"]["FormRegisterEntry"][];
            recap: components["schemas"]["FormRecap"][];
            /** Format: date */
            to: string;
            /** Format: int64 */
            total: number;
        };
        FormRegisterEntry: {
            /** Format: int32 */
            age_years: number;
            author_name: string;
            form: string;
            /** Format: uuid */
            id: string;
            level?: null | components["schemas"]["FormLevel"];
            mrn: string;
            outcome?: string | null;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            sex: components["schemas"]["Sex"];
            /** Format: date-time */
            signed_at?: string | null;
            title: string;
            unit_name: string;
            /** Format: date */
            visit_date: string;
            /** Format: uuid */
            visit_id: string;
        };
        FormResult: {
            alerts: components["schemas"]["FormOutcome"][];
            conclusion?: null | components["schemas"]["FormOutcome"];
            /** @description The patient is outside the group the form is meant for. */
            outside_group: boolean;
            scores: components["schemas"]["FormScoreResult"][];
        };
        FormRule: {
            advice?: string | null;
            label: string;
            level: components["schemas"]["FormLevel"];
            when: Record<string, never>;
        };
        /**
         * @description What a record of the form belongs to.
         * @enum {string}
         */
        FormScope: "visit" | "facility";
        FormScore: {
            /** @description The patient's age in years is added to the score. */
            add_age_years?: boolean;
            bands?: components["schemas"]["FormBand"][];
            /** @description Points that do not come from an answer, such as age. */
            extra?: components["schemas"]["FormPoints"][];
            /** @description The most points of any one item instead of their sum. */
            highest?: boolean;
            id: string;
            /** @description The items it adds up; every item with points when left out. */
            items?: string[];
            label: string;
            /** @description Number answers added as they are, such as the scores of scales. */
            sum?: string[];
        };
        FormScoreResult: {
            id: string;
            label: string;
            outcome?: null | components["schemas"]["FormOutcome"];
            /** Format: int32 */
            value: number;
        };
        FormSection: {
            hint?: string | null;
            items: components["schemas"]["FormItem"][];
            title: string;
        };
        /** @description The signed records of one form at a visit, side by side. */
        FormSeries: {
            definition: components["schemas"]["FormDefinition"];
            entries: components["schemas"]["FormSeriesEntry"][];
        };
        FormSeriesEntry: {
            answers: {
                [key: string]: unknown;
            };
            author_name: string;
            /** Format: uuid */
            id: string;
            /** Format: date-time */
            observed_at: string;
            result: components["schemas"]["FormResult"];
        };
        /** @description The signature of a patient, a relative or a witness. */
        FormSignature: {
            /**
             * @description What was drawn, as an SVG path in a box of 400 by 160. Without it
             *     the printed paper is signed by hand.
             */
            drawing?: string | null;
            name: string;
            /** @description The `id` of one of the form's `signers`. */
            role: string;
        };
        FormSigner: {
            id: string;
            /** @description "Pasien atau keluarga", "Saksi". */
            label: string;
            optional?: boolean;
        };
        /** @description Where the questions, points and cut-offs come from. */
        FormSource: {
            citation: string;
            url?: string | null;
        };
        /**
         * @description A clinical form record. A voided one was entered in error.
         * @enum {string}
         */
        FormStatus: "draft" | "signed" | "voided";
        /** @description A form in the list of forms to fill. */
        FormSummary: {
            applies?: null | components["schemas"]["FormApplies"];
            author: components["schemas"]["FormAuthor"];
            category: components["schemas"]["FormCategory"];
            code: string;
            description?: string | null;
            group: string;
            /** @description Takes scores only, because the wording belongs to someone else. */
            licensed: boolean;
            /** @description Whether a record belongs to a visit, or to a day in the facility. */
            scope: components["schemas"]["FormScope"];
            /** @description Filled again and again during a visit. */
            series: boolean;
            title: string;
        };
        FormUpdate: {
            answers: {
                [key: string]: unknown;
            };
            /**
             * Format: date-time
             * @description When it was observed; unchanged by default.
             */
            observed_at?: string | null;
            sign?: boolean;
            /** @description Who signed besides the author, for forms with `signers`. */
            signatures?: components["schemas"]["FormSignature"][];
        };
        FormVoid: {
            reason: string;
        };
        /** @enum {string} */
        Growth: "pending" | "no_growth" | "growth" | "contaminated";
        /** @description Someone who pays for patients besides themselves and BPJS. */
        Guarantor: {
            address?: string | null;
            code: string;
            contact?: string | null;
            email?: string | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["GuarantorKind"];
            name: string;
            /**
             * Format: int32
             * @description Days it has to pay a bill.
             */
            payment_days: number;
            phone?: string | null;
        };
        GuarantorInput: {
            address?: string | null;
            code: string;
            contact?: string | null;
            email?: string | null;
            is_active: boolean;
            kind: components["schemas"]["GuarantorKind"];
            name: string;
            /** Format: int32 */
            payment_days: number;
            phone?: string | null;
        };
        /**
         * @description Who pays for patients besides themselves and BPJS.
         * @enum {string}
         */
        GuarantorKind: "insurance" | "company" | "government" | "other";
        Health: {
            status: string;
            version: string;
        };
        HistoryVisit: {
            practitioner_name?: string | null;
            primary_code?: string | null;
            primary_display?: string | null;
            unit_name: string;
            /** Format: date */
            visit_date: string;
            /** Format: uuid */
            visit_id: string;
        };
        HrSettings: {
            /** Format: int32 */
            annual_leave_days: number;
        };
        Icd10Code: {
            code: string;
            display: string;
        };
        IncomeStatement: {
            expense: components["schemas"]["BalanceRow"][];
            expense_total: string;
            /** Format: date */
            from: string;
            /** @description Revenue less expense. */
            net: string;
            revenue: components["schemas"]["BalanceRow"][];
            revenue_total: string;
            /** Format: date */
            to: string;
        };
        InpatientReport: {
            /** Format: int64 */
            days: number;
            /** Format: date */
            from: string;
            /** Format: date */
            to: string;
            total: components["schemas"]["WardCensus"];
            wards: components["schemas"]["WardCensus"][];
        };
        /**
         * @description How much of a served tray was eaten.
         * @enum {string}
         */
        Intake: "none" | "quarter" | "half" | "three_quarters" | "all";
        IntakeInput: {
            /** Format: date */
            day: string;
            intake: components["schemas"]["Intake"];
            meal: components["schemas"]["Meal"];
        };
        Invoice: {
            /** Format: date-time */
            created_at: string;
            facility_name: string;
            /** Format: uuid */
            id: string;
            lines: components["schemas"]["InvoiceLine"][];
            /** @description The facility's text for the foot of every invoice. */
            note?: string | null;
            number: string;
            /** Format: date-time */
            paid_at?: string | null;
            patient: components["schemas"]["PatientSummary"];
            payment?: null | components["schemas"]["Payment"];
            status: components["schemas"]["InvoiceStatus"];
            /** @example 409000.00 */
            total: string;
            visit: components["schemas"]["Visit"];
            void_reason?: string | null;
            /** Format: date-time */
            voided_at?: string | null;
        };
        InvoiceLine: {
            /** @example 25000.00 */
            amount: string;
            description: string;
            kind: components["schemas"]["LineKind"];
            /** @example 1 */
            quantity: string;
            /** @example 25000.00 */
            unit_price: string;
        };
        /** @description Invoices a supplier handed in at one time. */
        InvoiceLodging: {
            /** @example 150000.00 */
            amount: string;
            created_by_name: string;
            /** Format: date-time */
            decided_at?: string | null;
            decided_by_name?: string | null;
            decision_note?: string | null;
            handed_by: string;
            /** Format: uuid */
            id: string;
            /** Format: int64 */
            items: number;
            /** Format: date */
            lodged_on: string;
            note?: string | null;
            number: string;
            status: components["schemas"]["LodgingStatus"];
            /** Format: uuid */
            supplier_id: string;
            supplier_name: string;
        };
        InvoiceLodgingDecision: {
            /** @description Required when they are sent back. */
            note?: string | null;
            /** @description False sends the invoices back. */
            validate: boolean;
        };
        InvoiceLodgingDetail: {
            lodging: components["schemas"]["InvoiceLodging"];
            payables: components["schemas"]["Payable"][];
        };
        InvoiceLodgingInput: {
            /** @description Who brought the invoices. */
            handed_by: string;
            /**
             * Format: date
             * @description Today when left out.
             */
            lodged_on?: string | null;
            note?: string | null;
            payable_ids?: string[];
            /** Format: uuid */
            supplier_id: string;
        };
        /** @description Settings of the facility's invoices. */
        InvoiceSettings: {
            /** @description Text at the foot of every invoice, such as the bank account. */
            note?: string | null;
        };
        /** @enum {string} */
        InvoiceStatus: "open" | "paid" | "void";
        Isolate: {
            antibiotics?: components["schemas"]["AntibioticResult"][];
            organism: string;
            /** @description Colony count or how much grew ("> 10^5 CFU/mL"). */
            quantity?: string | null;
            /** @description Resistance found: ESBL, MRSA, a carbapenemase. */
            resistance?: string | null;
        };
        Journal: {
            description: string;
            /** Format: date */
            entry_date: string;
            /** Format: uuid */
            id: string;
            lines: components["schemas"]["JournalLine"][];
            /** @description JU-2026-000001. */
            number: string;
            /** Format: date-time */
            posted_at: string;
            /** @description None for journals made by Rosela itself. */
            posted_by_name?: string | null;
            /** Format: uuid */
            reversed_by?: string | null;
            source: components["schemas"]["JournalSource"];
            /**
             * Format: uuid
             * @description The invoice, or the journal a reversal reverses.
             */
            source_id?: string | null;
            total: string;
        };
        JournalInput: {
            description: string;
            /** Format: date */
            entry_date: string;
            lines: components["schemas"]["JournalLineInput"][];
        };
        JournalLine: {
            account_code: string;
            /** Format: uuid */
            account_id: string;
            account_name: string;
            credit: string;
            debit: string;
            memo?: string | null;
        };
        JournalLineInput: {
            /** Format: uuid */
            account_id: string;
            /** @example 0 */
            credit?: string;
            /** @example 150000.00 */
            debit?: string;
            memo?: string | null;
        };
        /** @enum {string} */
        JournalSource: "manual" | "invoice" | "invoice_void" | "reversal" | "deposit" | "receivable" | "receivable_payment" | "payable" | "payable_change" | "payable_payment" | "cash_entry" | "cash_entry_void" | "fee" | "fee_void" | "fee_payment" | "fee_payment_void";
        /**
         * @description A returning patient identifies with their record number or NIK and
         *     their birth date; both must match.
         */
        KioskIdentify: {
            /** Format: date */
            birth_date: string;
            /** @description Medical record number or NIK. */
            identifier: string;
        };
        /** @description What a kiosk offers on its start screen. */
        KioskMenu: {
            /** @description Whether it registers returning patients at polyclinics. */
            outpatient: boolean;
            /** @description Service units it gives queue numbers for. */
            ticket_units: components["schemas"]["KioskTicketUnit"][];
        };
        KioskPatient: {
            /** @description Initials and masked name only; the kiosk screen is public. */
            initials: string;
            mrn: string;
        };
        KioskSchedule: {
            /** @example 12:00 */
            ends_at: string;
            practitioner_name: string;
            /**
             * Format: int64
             * @description Places left; absent when the schedule has no quota.
             */
            remaining?: number | null;
            /** Format: uuid */
            schedule_id: string;
            /** @example 08:00 */
            starts_at: string;
        };
        /** @description A polyclinic open today, as the kiosk offers it. */
        KioskService: {
            schedules: components["schemas"]["KioskSchedule"][];
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
        };
        /** @description The number printed at a kiosk; nothing about the patient. */
        KioskServiceTicket: {
            /**
             * Format: int64
             * @description Numbers ahead at the time of printing.
             */
            ahead: number;
            queue_code: string;
            /** Format: date */
            ticket_date: string;
            unit_name: string;
        };
        /** @description What the kiosk prints. */
        KioskTicket: {
            /**
             * Format: int64
             * @description Patients ahead in the queue at the time of printing.
             */
            ahead: number;
            initials: string;
            mrn: string;
            practitioner_name?: string | null;
            queue_code: string;
            unit_name: string;
            /** Format: date */
            visit_date: string;
        };
        KioskTicketRequest: {
            /** Format: uuid */
            unit_id: string;
        };
        KioskTicketUnit: {
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
            /**
             * Format: int64
             * @description Numbers waiting now.
             */
            waiting: number;
        };
        KioskVisitRequest: {
            /** Format: date */
            birth_date: string;
            identifier: string;
            /** Format: uuid */
            schedule_id?: string | null;
            /** Format: uuid */
            unit_id: string;
        };
        LabOrder: {
            cancelled_reason?: string | null;
            clinical_note?: string | null;
            /** Format: date-time */
            collected_at?: string | null;
            collected_by_name?: string | null;
            conclusion?: string | null;
            entry: components["schemas"]["LabOrderEntry"];
            /** @description A released result is critical: the ordering doctor must be told. */
            has_critical: boolean;
            items: components["schemas"]["LabOrderItem"][];
            /** @description The doctor responsible for the laboratory when it was released. */
            responsible_name?: string | null;
            suggestion?: string | null;
            /** Format: date-time */
            validated_at?: string | null;
            validated_by_name?: string | null;
        };
        /** @description An order in the laboratory's work list. */
        LabOrderEntry: {
            /** Format: int32 */
            age_years: number;
            /** Format: uuid */
            id: string;
            /** Format: int64 */
            item_count: number;
            mrn: string;
            number: string;
            /** Format: date-time */
            ordered_at: string;
            ordered_by_name: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            priority: components["schemas"]["Priority"];
            queue_code: string;
            sex: components["schemas"]["Sex"];
            status: components["schemas"]["LabOrderStatus"];
            unit_name: string;
            /** Format: uuid */
            visit_id: string;
        };
        /** @description Tests ordered for a visit, during its examination. */
        LabOrderInput: {
            /** @description Clinical information for the laboratory: suspected diagnosis, drugs. */
            clinical_note?: string | null;
            /** @description Panels, whose tests are added. A test ordered twice is done once. */
            panel_ids?: string[];
            priority: components["schemas"]["Priority"];
            test_ids?: string[];
        };
        LabOrderItem: {
            /** Format: uuid */
            id: string;
            /** @description The panel it was ordered in. */
            panel_name?: string | null;
            /** @description The reference as printed: "12 - 16" or "Negatif". */
            reference?: string | null;
            /** @description Earlier values this one replaced, newest first. */
            replaced: components["schemas"]["LabResult"][];
            result?: null | components["schemas"]["LabResult"];
            section: string;
            specimen: components["schemas"]["Specimen"];
            /** Format: uuid */
            test_id: string;
            test_name: string;
            unit?: string | null;
            value_type: components["schemas"]["ValueType"];
        };
        /**
         * @description Where a laboratory order stands.
         * @enum {string}
         */
        LabOrderStatus: "ordered" | "collected" | "resulted" | "validated" | "cancelled";
        /** @description Tests ordered as one, for example Darah lengkap. */
        LabPanel: {
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
            /** Format: int32 */
            position: number;
            /** Format: uuid */
            tariff_id?: string | null;
            /** @description In the order they are reported. */
            test_ids: string[];
        };
        LabPanelInput: {
            /** @description Ignored when changing a panel. */
            code: string;
            is_active?: boolean;
            name: string;
            /** Format: int32 */
            position?: number;
            /**
             * Format: uuid
             * @description Charged once for the panel; without one each test is charged.
             */
            tariff_id?: string | null;
            test_ids: string[];
        };
        LabResult: {
            /** @description Why a released value was changed. */
            correction_reason?: string | null;
            /** Format: date-time */
            entered_at: string;
            entered_by_name: string;
            flag: components["schemas"]["ResultFlag"];
            note?: string | null;
            /** @example 13.2 */
            value_numeric?: string | null;
            value_text?: string | null;
        };
        LabTest: {
            code: string;
            /** @example 20 */
            critical_high?: string | null;
            /** @example 7 */
            critical_low?: string | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            loinc_code?: string | null;
            name: string;
            /** Format: int32 */
            position: number;
            /**
             * @description Ranges by sex and age; the first that fits the patient is used, else
             *     the range above.
             */
            ranges: components["schemas"]["PatientRange"][];
            /** @example 16 */
            reference_high?: string | null;
            /** @example 12 */
            reference_low?: string | null;
            reference_text?: string | null;
            /** @description Group on the order form and the report, for example Hematologi. */
            section: string;
            specimen: components["schemas"]["Specimen"];
            /** Format: uuid */
            tariff_id?: string | null;
            unit?: string | null;
            value_type: components["schemas"]["ValueType"];
        };
        LabTestInput: {
            /** @description Ignored when changing a test. */
            code: string;
            critical_high?: string | null;
            critical_low?: string | null;
            is_active?: boolean;
            loinc_code?: string | null;
            name: string;
            /** Format: int32 */
            position?: number;
            ranges?: components["schemas"]["PatientRange"][];
            reference_high?: string | null;
            reference_low?: string | null;
            reference_text?: string | null;
            section: string;
            specimen: components["schemas"]["Specimen"];
            /** Format: uuid */
            tariff_id?: string | null;
            unit?: string | null;
            value_type: components["schemas"]["ValueType"];
        };
        Leave: {
            /** Format: int32 */
            days: number;
            /** Format: date-time */
            decided_at?: string | null;
            decided_by_name?: string | null;
            decision_note?: string | null;
            /** Format: uuid */
            employee_id: string;
            employee_name: string;
            /** Format: date */
            first_day: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["LeaveKind"];
            /** Format: date */
            last_day: string;
            reason: string;
            /** Format: date-time */
            requested_at: string;
            status: components["schemas"]["LeaveStatus"];
        };
        LeaveDecision: {
            approve: boolean;
            note?: string | null;
        };
        LeaveInput: {
            /** Format: date */
            first_day: string;
            kind: components["schemas"]["LeaveKind"];
            /** Format: date */
            last_day: string;
            reason: string;
        };
        /** @enum {string} */
        LeaveKind: "annual" | "sick" | "permission" | "maternity" | "other";
        /** @enum {string} */
        LeaveStatus: "pending" | "approved" | "rejected" | "cancelled";
        Ledger: {
            account: components["schemas"]["Account"];
            closing: string;
            entries: components["schemas"]["LedgerEntry"][];
            /** Format: date */
            from: string;
            opening: string;
            /** Format: date */
            to: string;
        };
        LedgerEntry: {
            /** @description Running balance on the account's normal side. */
            balance: string;
            credit: string;
            debit: string;
            description: string;
            /** Format: date */
            entry_date: string;
            /** Format: uuid */
            journal_id: string;
            memo?: string | null;
            number: string;
        };
        /** @description One line of the stock card (kartu stok). */
        LedgerLine: {
            /**
             * @description Balance of this batch in this store after the movement.
             * @example 30
             */
            balance_after: string;
            batch_no: string;
            /** Format: date-time */
            created_at: string;
            /** Format: date */
            expiry_date: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["MovementKind"];
            /**
             * @description Signed: stock in is positive.
             * @example -10
             */
            quantity: string;
            reference_no: string;
            user_name: string;
        };
        /** @enum {string} */
        LineKind: "registration" | "consultation" | "procedure" | "drug" | "laboratory" | "radiology" | "room" | "doctor_visit" | "surgery" | "extra" | "discount";
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Account: {
            items: {
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                /** @description Cash in hand or at the bank. */
                is_cash: boolean;
                kind: components["schemas"]["AccountKind"];
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Adjustment: {
            items: {
                /** @example 150000.00 */
                amount: string;
                /** Format: date-time */
                created_at: string;
                created_by_name: string;
                description: string;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["AdjustmentKind"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Admission: {
            items: {
                admission_diagnosis: string;
                admission_note?: string | null;
                /** Format: date-time */
                admitted_at: string;
                admitted_by_name: string;
                /** Format: uuid */
                attending_id: string;
                attending_name: string;
                bed_code?: string | null;
                /** Format: uuid */
                bed_id?: string | null;
                care_class: components["schemas"]["CareClass"];
                discharge?: null | components["schemas"]["Discharge"];
                entitled_class?: null | components["schemas"]["EntitledClass"];
                /**
                 * Format: int64
                 * @description Days so far, or of the whole stay once discharged.
                 */
                length_of_stay: number;
                origin: components["schemas"]["AdmissionOrigin"];
                /** Format: uuid */
                origin_visit_id?: string | null;
                room_name?: string | null;
                /**
                 * @description Every bed of the stay, oldest first; filled when one admission is
                 *     opened.
                 */
                stays: components["schemas"]["BedStay"][];
                visit: components["schemas"]["Visit"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Allergy: {
            items: {
                /** Format: uuid */
                id: string;
                reaction?: string | null;
                /** Format: date-time */
                recorded_at: string;
                severity?: null | components["schemas"]["AllergySeverity"];
                substance: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_AplicaresRoom: {
            items: {
                /** Format: int64 */
                available: number;
                /** Format: int64 */
                capacity: number;
                care_class: components["schemas"]["CareClass"];
                class_code: string;
                code: string;
                is_active: boolean;
                last_error?: string | null;
                name: string;
                /** Format: uuid */
                room_id: string;
                /** Format: date-time */
                sent_at?: string | null;
                /** Format: int32 */
                sent_available?: number | null;
                /**
                 * Format: int32
                 * @description What BPJS was last told.
                 */
                sent_capacity?: number | null;
                status?: null | components["schemas"]["AplicaresStatus"];
                unit_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Asset: {
            items: {
                /** Format: date */
                acquired_on?: string | null;
                brand?: string | null;
                /** Format: date */
                calibration_due?: string | null;
                /** Format: int32 */
                calibration_months?: number | null;
                /** @description The facility's own grouping. */
                category?: string | null;
                condition: components["schemas"]["AssetCondition"];
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["AssetKind"];
                /** Format: date */
                maintenance_due?: string | null;
                /**
                 * Format: int32
                 * @description Months between two rounds of maintenance.
                 */
                maintenance_months?: number | null;
                maker?: string | null;
                model?: string | null;
                name: string;
                note?: string | null;
                number: string;
                place?: string | null;
                price?: string | null;
                serial_no?: string | null;
                source: components["schemas"]["AssetSource"];
                status: components["schemas"]["AssetStatus"];
                /**
                 * Format: int32
                 * @description Days a set stays sterile, for instrument sets.
                 */
                sterile_days?: number | null;
                /** Format: date */
                sterile_until?: string | null;
                /** Format: uuid */
                supplier_id?: string | null;
                supplier_name?: string | null;
                /**
                 * Format: uuid
                 * @description Where it is. Moving it later is a movement.
                 */
                unit_id?: string | null;
                unit_name?: string | null;
                /** Format: date */
                warranty_until?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_AssetWork: {
            items: {
                /** Format: uuid */
                asset_id?: string | null;
                asset_number?: string | null;
                cost?: string | null;
                description: string;
                done_by?: string | null;
                /** Format: date-time */
                finished_at?: string | null;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["AssetWorkKind"];
                number: string;
                outside?: boolean | null;
                /** Format: date-time */
                requested_at: string;
                requested_by_name: string;
                result?: string | null;
                /** Format: date-time */
                started_at?: string | null;
                status: components["schemas"]["AssetWorkStatus"];
                /** @description The name of the piece, or what was named instead. */
                subject: string;
                unit_name?: string | null;
                urgent: boolean;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Attendance: {
            items: {
                /** Format: date-time */
                clock_in_at: string;
                /** Format: date-time */
                clock_out_at?: string | null;
                /** @description The reason of a correction by HR. */
                correction?: string | null;
                /** Format: date */
                day: string;
                /** Format: int32 */
                early_minutes: number;
                /** Format: uuid */
                employee_id: string;
                employee_name: string;
                /** Format: uuid */
                id: string;
                /** Format: int32 */
                late_minutes: number;
                note?: string | null;
                shift_code?: string | null;
                /** Format: uuid */
                shift_id?: string | null;
                source: components["schemas"]["ClockSource"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_AuditEvent: {
            items: {
                action: string;
                /** Format: uuid */
                actor_user_id?: string | null;
                actor_username?: string | null;
                details: unknown;
                /** Format: uuid */
                id: string;
                ip?: string | null;
                /** Format: date-time */
                occurred_at: string;
                outcome: string;
                reason?: string | null;
                request_id?: string | null;
                resource_id?: string | null;
                resource_type: string;
                /** Format: int64 */
                seq: number;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_BankPayment: {
            items: {
                /** @example 409000.00 */
                amount: string;
                /** Format: date-time */
                checked_at?: string | null;
                /** Format: date-time */
                created_at: string;
                /** Format: date-time */
                expires_at: string;
                /** Format: uuid */
                id: string;
                /** Format: uuid */
                invoice_id: string;
                invoice_number: string;
                method: components["schemas"]["BankMethod"];
                /**
                 * @description Paid at the bank, but the invoice total had changed: the cashier
                 *     settles the difference.
                 */
                mismatch: boolean;
                /** Format: date-time */
                paid_at?: string | null;
                patient_name: string;
                /** @description The QRIS payload to draw as a QR code. */
                qr_content?: string | null;
                reference: string;
                status: components["schemas"]["BankPaymentStatus"];
                virtual_account_no?: string | null;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_BedAvailability: {
            items: {
                /** Format: int64 */
                available: number;
                /** Format: int64 */
                capacity: number;
                care_class: components["schemas"]["CareClass"];
                /** Format: int64 */
                occupied: number;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_BoardBed: {
            items: {
                bed_code: string;
                /** Format: uuid */
                bed_id: string;
                care_class: components["schemas"]["CareClass"];
                occupant?: null | components["schemas"]["BedOccupant"];
                room_code: string;
                /** Format: uuid */
                room_id: string;
                room_name: string;
                room_sex: components["schemas"]["RoomSex"];
                status: components["schemas"]["BedStatus"];
                /** Format: date-time */
                status_at: string;
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_BoardUnit: {
            items: {
                calling?: null | components["schemas"]["BoardTicket"];
                /** @description The next numbers, at most five. */
                next: components["schemas"]["BoardTicket"][];
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
                /** Format: int64 */
                waiting: number;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_CashCategory: {
            items: {
                /** Format: uuid */
                account_id: string;
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["CashKind"];
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_CashEntry: {
            items: {
                /** Format: uuid */
                account_id?: string | null;
                account_name?: string | null;
                /** @example 150000.00 */
                amount: string;
                /** Format: uuid */
                category_id: string;
                category_name: string;
                /** Format: date-time */
                created_at: string;
                created_by_name: string;
                description: string;
                /** Format: date */
                entry_date: string;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["CashKind"];
                method: components["schemas"]["PayMethod"];
                number: string;
                party?: string | null;
                reference?: string | null;
                /** Format: uuid */
                request_id?: string | null;
                request_number?: string | null;
                void_reason?: string | null;
                /** Format: date-time */
                voided_at?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_CashierShift: {
            items: {
                /** Format: date-time */
                closed_at?: string | null;
                /** @example 150000.00 */
                counted_cash?: string | null;
                /**
                 * @description The cash there should be: now for an open shift, at closing otherwise.
                 * @example 150000.00
                 */
                expected_cash: string;
                /** Format: uuid */
                id: string;
                note?: string | null;
                /** Format: date-time */
                opened_at: string;
                /** @example 150000.00 */
                opening_cash: string;
                sums: components["schemas"]["CashSum"][];
                user_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_ChecklistPhaseItems: {
            items: {
                items: components["schemas"]["ChecklistItem"][];
                phase: components["schemas"]["ChecklistPhase"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_ClassTariff: {
            items: {
                amount?: string | null;
                care_class: components["schemas"]["CareClass"];
                /** Format: uuid */
                tariff_id?: string | null;
                tariff_name?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Collection: {
            items: {
                /** @example 150000.00 */
                amount: string;
                /** Format: date-time */
                approved_at?: string | null;
                approved_by_name?: string | null;
                created_by_name: string;
                debtor: components["schemas"]["Debtor"];
                debtor_address?: string | null;
                debtor_name: string;
                /** Format: date */
                due_on: string;
                /** Format: uuid */
                guarantor_id?: string | null;
                /** Format: uuid */
                id: string;
                /** Format: date */
                issued_on: string;
                /** Format: int64 */
                items: number;
                note?: string | null;
                number: string;
                /** @example 150000.00 */
                settled: string;
                status: components["schemas"]["CollectionStatus"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_CostRequest: {
            items: {
                /** @example 150000.00 */
                amount: string;
                /** @example 150000.00 */
                approved_amount?: string | null;
                /** Format: date-time */
                created_at: string;
                created_by_name: string;
                /** Format: date-time */
                decided_at?: string | null;
                decided_by_name?: string | null;
                decision_note?: string | null;
                /** Format: uuid */
                id: string;
                is_mine: boolean;
                /** Format: date */
                needed_on?: string | null;
                number: string;
                /** @description The cash book entry that paid it out. */
                paid_number?: string | null;
                purpose: string;
                reason?: string | null;
                status: components["schemas"]["CostRequestStatus"];
                /** Format: uuid */
                unit_id?: string | null;
                unit_name?: string | null;
                urgency: components["schemas"]["CostUrgency"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Creditor: {
            items: {
                address?: string | null;
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
                phone?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Deposit: {
            items: {
                /**
                 * @description Below zero when the deposit shrank.
                 * @example 150000.00
                 */
                amount: string;
                /** Format: date-time */
                created_at: string;
                created_by_name: string;
                /** Format: uuid */
                id: string;
                invoice_number?: string | null;
                kind: components["schemas"]["DepositKind"];
                method?: null | components["schemas"]["MoneyMethod"];
                mrn: string;
                note?: string | null;
                number: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                reference?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_DepositBalance: {
            items: {
                /** @example 150000.00 */
                balance: string;
                mrn: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Device: {
            items: {
                /** Format: date-time */
                created_at: string;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["DeviceKind"];
                /** Format: date-time */
                last_seen_at?: string | null;
                mode: components["schemas"]["DeviceMode"];
                name: string;
                /** Format: date-time */
                paired_at?: string | null;
                /** Format: date-time */
                pairing_expires_at?: string | null;
                /** @description `waiting` for a pairing code to be used, `paired`, or `revoked`. */
                status: string;
                /** @description The units the device serves. Empty: every unit of the facility. */
                units: components["schemas"]["DeviceUnit"][];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Diet: {
            items: {
                code: string;
                description?: string | null;
                /** Format: int32 */
                energy_kcal?: number | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["DietKind"];
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Drug: {
            items: {
                code: string;
                form: components["schemas"]["DrugForm"];
                generic_name?: string | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kfa_code?: string | null;
                /**
                 * @description Below this quantity, across all stores, the drug shows as low.
                 * @example 100
                 */
                min_stock: string;
                name: string;
                /** @example 1500.00 */
                price: string;
                strength?: string | null;
                unit: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_EmergencyVisit: {
            items: {
                arrival_mode: components["schemas"]["ArrivalMode"];
                /** Format: date-time */
                arrived_at: string;
                brought_by?: string | null;
                case_kind: components["schemas"]["CaseKind"];
                chief_complaint: string;
                destination?: string | null;
                disposition?: null | components["schemas"]["Disposition"];
                /** Format: date-time */
                disposition_at?: string | null;
                disposition_by_name?: string | null;
                disposition_note?: string | null;
                disposition_reason?: string | null;
                /** @description True when the target passed and no doctor started the examination. */
                overdue: boolean;
                referred_from?: string | null;
                /**
                 * Format: int64
                 * @description Minutes within which a doctor should see the patient, from the
                 *     triage level.
                 */
                target_minutes?: number | null;
                /** Format: date-time */
                time_of_death?: string | null;
                /** Format: int32 */
                triage_level?: number | null;
                /** Format: date-time */
                triaged_at?: string | null;
                /** @description Every triage, newest first; filled when one visit is opened. */
                triages: components["schemas"]["Triage"][];
                /** @description True when the patient was registered without identity. */
                unidentified: boolean;
                visit: components["schemas"]["Visit"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Employee: {
            items: {
                employee_number: string;
                /** Format: uuid */
                facility_id: string;
                full_name: string;
                /** Format: uuid */
                id: string;
                /** @description SATUSEHAT practitioner ID. */
                ihs_number?: string | null;
                is_active: boolean;
                nik?: string | null;
                practitioner_kind?: null | components["schemas"]["PractitionerKind"];
                profession: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Facility: {
            items: {
                /** @description The letterhead of what the facility gives out. */
                address?: string | null;
                code: string;
                /** Format: date-time */
                created_at: string;
                email?: string | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["FacilityKind"];
                name: string;
                phone?: string | null;
                province?: string | null;
                regency?: string | null;
                time_zone: components["schemas"]["FacilityTimeZone"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_FacilityUser: {
            items: {
                /** Format: date-time */
                created_at: string;
                display_name: string;
                /**
                 * Format: uuid
                 * @description The employee record this account is in this facility, if any: the
                 *     author of notes and the owner of the mobile round list.
                 */
                employee_id?: string | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                /** Format: date-time */
                last_login_at?: string | null;
                mfa_enabled: boolean;
                must_change_password: boolean;
                /** @description Roles held in this facility. */
                role_ids: string[];
                username: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Fee: {
            items: {
                /**
                 * @description Below zero for one taken back after its invoice was voided.
                 * @example 150000.00
                 */
                amount: string;
                description: string;
                /**
                 * Format: uuid
                 * @description None until someone is named.
                 */
                employee_id?: string | null;
                employee_name?: string | null;
                /**
                 * Format: date
                 * @description The day the invoice was paid.
                 */
                fee_date: string;
                /** Format: uuid */
                id: string;
                invoice_number: string;
                /** @example 150000.00 */
                line_amount: string;
                mrn: string;
                part: components["schemas"]["FeePart"];
                patient_name: string;
                payer: components["schemas"]["Payer"];
                payment_number?: string | null;
                /** @example 150000.00 */
                quantity: string;
                unit_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_FeeEarned: {
            items: {
                /** @example 150000.00 */
                anaesthetist: string;
                /** @example 150000.00 */
                doctor: string;
                /**
                 * Format: uuid
                 * @description None for the shares that name nobody.
                 */
                employee_id?: string | null;
                employee_name?: string | null;
                /** @example 150000.00 */
                nurse: string;
                /** @example 150000.00 */
                referral: string;
                /** @example 150000.00 */
                total: string;
                /** @example 150000.00 */
                unpaid: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_FeePayment: {
            items: {
                account_name?: string | null;
                /** Format: date-time */
                created_at: string;
                /** Format: uuid */
                employee_id: string;
                employee_name: string;
                /** @example 150000.00 */
                gross: string;
                /** Format: uuid */
                id: string;
                method: components["schemas"]["PayMethod"];
                /** @example 150000.00 */
                net: string;
                note?: string | null;
                number: string;
                paid_by_name: string;
                /** Format: date */
                paid_on: string;
                /** Format: date */
                period_from: string;
                /** Format: date */
                period_to: string;
                reference?: string | null;
                /** @example 150000.00 */
                tax: string;
                void_reason?: string | null;
                /** Format: date-time */
                voided_at?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_FhirClient: {
            items: {
                client_id: string;
                /** Format: date-time */
                created_at: string;
                /** Format: uuid */
                id: string;
                /** @description Whether Patient carries the patient's telephone and address. */
                include_contact: boolean;
                is_active: boolean;
                /** Format: date-time */
                last_used_at?: string | null;
                name: string;
                purpose: string;
                /** @description The FHIR resource types the party may read. */
                resource_types: string[];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_FormEntry: {
            items: {
                author_name: string;
                author_profession?: string | null;
                category: components["schemas"]["FormCategory"];
                /** Format: date-time */
                created_at: string;
                form: string;
                /** Format: uuid */
                id: string;
                is_mine: boolean;
                level?: null | components["schemas"]["FormLevel"];
                /** Format: date-time */
                observed_at: string;
                /**
                 * @description The conclusion; empty while a draft is incomplete, and for a form
                 *     that only records what was found.
                 */
                outcome?: string | null;
                /**
                 * Format: uuid
                 * @description A later record corrects this one.
                 */
                replaced_by?: string | null;
                /** @description Its form is filled again and again during a visit. */
                series: boolean;
                /** Format: date-time */
                signed_at?: string | null;
                status: components["schemas"]["FormStatus"];
                title: string;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_FormSummary: {
            items: {
                applies?: null | components["schemas"]["FormApplies"];
                author: components["schemas"]["FormAuthor"];
                category: components["schemas"]["FormCategory"];
                code: string;
                description?: string | null;
                group: string;
                /** @description Takes scores only, because the wording belongs to someone else. */
                licensed: boolean;
                /** @description Whether a record belongs to a visit, or to a day in the facility. */
                scope: components["schemas"]["FormScope"];
                /** @description Filled again and again during a visit. */
                series: boolean;
                title: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Guarantor: {
            items: {
                address?: string | null;
                code: string;
                contact?: string | null;
                email?: string | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["GuarantorKind"];
                name: string;
                /**
                 * Format: int32
                 * @description Days it has to pay a bill.
                 */
                payment_days: number;
                phone?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Icd10Code: {
            items: {
                code: string;
                display: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_InvoiceLodging: {
            items: {
                /** @example 150000.00 */
                amount: string;
                created_by_name: string;
                /** Format: date-time */
                decided_at?: string | null;
                decided_by_name?: string | null;
                decision_note?: string | null;
                handed_by: string;
                /** Format: uuid */
                id: string;
                /** Format: int64 */
                items: number;
                /** Format: date */
                lodged_on: string;
                note?: string | null;
                number: string;
                status: components["schemas"]["LodgingStatus"];
                /** Format: uuid */
                supplier_id: string;
                supplier_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Journal: {
            items: {
                description: string;
                /** Format: date */
                entry_date: string;
                /** Format: uuid */
                id: string;
                lines: components["schemas"]["JournalLine"][];
                /** @description JU-2026-000001. */
                number: string;
                /** Format: date-time */
                posted_at: string;
                /** @description None for journals made by Rosela itself. */
                posted_by_name?: string | null;
                /** Format: uuid */
                reversed_by?: string | null;
                source: components["schemas"]["JournalSource"];
                /**
                 * Format: uuid
                 * @description The invoice, or the journal a reversal reverses.
                 */
                source_id?: string | null;
                total: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_KioskService: {
            items: {
                schedules: components["schemas"]["KioskSchedule"][];
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_LabOrder: {
            items: {
                cancelled_reason?: string | null;
                clinical_note?: string | null;
                /** Format: date-time */
                collected_at?: string | null;
                collected_by_name?: string | null;
                conclusion?: string | null;
                entry: components["schemas"]["LabOrderEntry"];
                /** @description A released result is critical: the ordering doctor must be told. */
                has_critical: boolean;
                items: components["schemas"]["LabOrderItem"][];
                /** @description The doctor responsible for the laboratory when it was released. */
                responsible_name?: string | null;
                suggestion?: string | null;
                /** Format: date-time */
                validated_at?: string | null;
                validated_by_name?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_LabOrderEntry: {
            items: {
                /** Format: int32 */
                age_years: number;
                /** Format: uuid */
                id: string;
                /** Format: int64 */
                item_count: number;
                mrn: string;
                number: string;
                /** Format: date-time */
                ordered_at: string;
                ordered_by_name: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                priority: components["schemas"]["Priority"];
                queue_code: string;
                sex: components["schemas"]["Sex"];
                status: components["schemas"]["LabOrderStatus"];
                unit_name: string;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_LabPanel: {
            items: {
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
                /** Format: int32 */
                position: number;
                /** Format: uuid */
                tariff_id?: string | null;
                /** @description In the order they are reported. */
                test_ids: string[];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_LabTest: {
            items: {
                code: string;
                /** @example 20 */
                critical_high?: string | null;
                /** @example 7 */
                critical_low?: string | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                loinc_code?: string | null;
                name: string;
                /** Format: int32 */
                position: number;
                /**
                 * @description Ranges by sex and age; the first that fits the patient is used, else
                 *     the range above.
                 */
                ranges: components["schemas"]["PatientRange"][];
                /** @example 16 */
                reference_high?: string | null;
                /** @example 12 */
                reference_low?: string | null;
                reference_text?: string | null;
                /** @description Group on the order form and the report, for example Hematologi. */
                section: string;
                specimen: components["schemas"]["Specimen"];
                /** Format: uuid */
                tariff_id?: string | null;
                unit?: string | null;
                value_type: components["schemas"]["ValueType"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Leave: {
            items: {
                /** Format: int32 */
                days: number;
                /** Format: date-time */
                decided_at?: string | null;
                decided_by_name?: string | null;
                decision_note?: string | null;
                /** Format: uuid */
                employee_id: string;
                employee_name: string;
                /** Format: date */
                first_day: string;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["LeaveKind"];
                /** Format: date */
                last_day: string;
                reason: string;
                /** Format: date-time */
                requested_at: string;
                status: components["schemas"]["LeaveStatus"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_LedgerLine: {
            items: {
                /**
                 * @description Balance of this batch in this store after the movement.
                 * @example 30
                 */
                balance_after: string;
                batch_no: string;
                /** Format: date-time */
                created_at: string;
                /** Format: date */
                expiry_date: string;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["MovementKind"];
                /**
                 * @description Signed: stock in is positive.
                 * @example -10
                 */
                quantity: string;
                reference_no: string;
                user_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_MealListEntry: {
            items: {
                /** Format: int32 */
                age_years: number;
                /** @description The latest screening found a risk of malnutrition. */
                at_risk: boolean;
                bed_code?: string | null;
                /**
                 * Format: uuid
                 * @description The diet in force for this meal; none when nothing was ordered yet.
                 */
                diet_id?: string | null;
                diet_kind?: null | components["schemas"]["DietKind"];
                diet_name?: string | null;
                diet_note?: string | null;
                intake?: null | components["schemas"]["Intake"];
                mrn: string;
                patient_name: string;
                restrictions?: string | null;
                room_name?: string | null;
                /** Format: date-time */
                served_at?: string | null;
                sex: components["schemas"]["Sex"];
                status?: null | components["schemas"]["MealStatus"];
                /** Format: uuid */
                visit_id: string;
                ward_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PasskeyInfo: {
            items: {
                /** Format: date-time */
                created_at: string;
                /** Format: uuid */
                id: string;
                /** Format: date-time */
                last_used_at?: string | null;
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PatientSummary: {
            items: {
                address?: string | null;
                /** Format: date */
                birth_date: string;
                full_name: string;
                /** Format: uuid */
                id: string;
                mrn: string;
                /** @example ************0001 */
                nik_masked?: string | null;
                sex: components["schemas"]["Sex"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Payable: {
            items: {
                /** @example 150000.00 */
                amount: string;
                /** Format: uuid */
                creditor_id?: string | null;
                description: string;
                domain?: null | components["schemas"]["PurchaseDomain"];
                /** Format: date */
                due_on: string;
                /** Format: uuid */
                id: string;
                invoice_no?: string | null;
                /** Format: date */
                issued_on: string;
                kind: components["schemas"]["PayableKind"];
                /** Format: uuid */
                lodging_id?: string | null;
                lodging_number?: string | null;
                lodging_status?: null | components["schemas"]["LodgingStatus"];
                number: string;
                /** @example 150000.00 */
                outstanding: string;
                overdue: boolean;
                owed_to: string;
                /** @description The goods receipt it follows from. */
                receipt_number?: string | null;
                /** @example 150000.00 */
                settled: string;
                status: components["schemas"]["PayableStatus"];
                /** Format: uuid */
                supplier_id?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PayablePayment: {
            items: {
                /** @description The account it was paid from, when not that of the method. */
                account_name?: string | null;
                /** @example 150000.00 */
                amount: string;
                /** @example 150000.00 */
                deduction: string;
                /** Format: uuid */
                id: string;
                invoice_no?: string | null;
                method: components["schemas"]["PayMethod"];
                note?: string | null;
                /** @description Payments made at one time share their number. */
                number: string;
                owed_to: string;
                paid_by_name: string;
                /** Format: date */
                paid_on: string;
                /** Format: uuid */
                payable_id: string;
                payable_number: string;
                reference?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PendingAdmission: {
            items: {
                /** @description The ward the emergency doctor wrote down. */
                destination?: string | null;
                /** @description The primary diagnosis of the emergency visit, if any. */
                diagnosis?: string | null;
                /** Format: date-time */
                disposition_at: string;
                mrn: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                payer: components["schemas"]["Payer"];
                /** Format: uuid */
                practitioner_id?: string | null;
                practitioner_name?: string | null;
                sex: components["schemas"]["Sex"];
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Permission: {
            items: {
                code: string;
                /** @description English description from the catalogue; clients show their own text. */
                description: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PharmacyEntry: {
            items: {
                /** Format: int32 */
                age_years: number;
                /** Format: date-time */
                dispensed_at?: string | null;
                /** Format: int64 */
                item_count: number;
                mrn: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                prescriber_name: string;
                /** Format: uuid */
                prescription_id: string;
                queue_code: string;
                /** Format: date-time */
                reviewed_at?: string | null;
                sex: components["schemas"]["Sex"];
                status: components["schemas"]["PrescriptionStatus"];
                /** Format: date-time */
                submitted_at?: string | null;
                unit_name: string;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Phrase: {
            items: {
                /** @description The text of a template; a phrase is its title. */
                body?: string | null;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                /** @description `nursing_adult`, `radiology_report`, `education` and so on. */
                list: string;
                /**
                 * Format: uuid
                 * @description The nursing problem that a plan belongs to.
                 */
                parent_id?: string | null;
                title: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PortalFacility: {
            items: {
                /** Format: uuid */
                id: string;
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PortalInvoice: {
            items: {
                /** Format: date-time */
                created_at: string;
                number: string;
                /** Format: date-time */
                paid_at?: string | null;
                status: components["schemas"]["InvoiceStatus"];
                total: string;
                unit_name: string;
                /** Format: date */
                visit_date: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PortalLabOrder: {
            items: {
                conclusion?: string | null;
                items: components["schemas"]["PortalLabItem"][];
                number: string;
                /** Format: date-time */
                validated_at: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PortalRadiologyReport: {
            items: {
                exam_name: string;
                findings: string;
                impression: string;
                modality: string;
                number: string;
                /** Format: date-time */
                reported_at: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PortalVisit: {
            items: {
                /** @description ICD-10 code and name, the primary diagnosis first. */
                diagnoses: string[];
                /** Format: uuid */
                id: string;
                payer: components["schemas"]["Payer"];
                practitioner_name?: string | null;
                status: components["schemas"]["VisitStatus"];
                unit_name: string;
                /** Format: date */
                visit_date: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_PostingRule: {
            items: {
                /**
                 * Format: uuid
                 * @description None: not posted yet.
                 */
                account_id?: string | null;
                /** @description `payment.cash`, `line.drug`, ... */
                key: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_QualityEntry: {
            items: {
                /** @description The answers, to show the main ones in a list. */
                answers: {
                    [key: string]: unknown;
                };
                author_name: string;
                category: components["schemas"]["FormCategory"];
                /** Format: date-time */
                created_at: string;
                form: string;
                /** Format: uuid */
                id: string;
                level?: null | components["schemas"]["FormLevel"];
                mrn?: string | null;
                /** Format: date */
                occurred_on: string;
                outcome?: string | null;
                patient_name?: string | null;
                status: components["schemas"]["QualityStatus"];
                title: string;
                /** Format: uuid */
                unit_id?: string | null;
                unit_name?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_QueueEntry: {
            items: {
                visit: components["schemas"]["Visit"];
                vitals?: null | components["schemas"]["VitalSigns"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_RadiologyExam: {
            items: {
                body_part?: string | null;
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                loinc_code?: string | null;
                modality: components["schemas"]["Modality"];
                name: string;
                /** Format: uuid */
                tariff_id?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_RadiologyOrder: {
            items: {
                /** Format: int32 */
                age_years: number;
                /** Format: date */
                birth_date: string;
                body_part?: string | null;
                cancelled_reason?: string | null;
                clinical_note?: string | null;
                /** @description Earlier reports an addendum followed, newest first. */
                earlier_reports: components["schemas"]["RadiologyReport"][];
                exam_name: string;
                /** Format: uuid */
                id: string;
                modality: components["schemas"]["Modality"];
                mrn: string;
                /** @description Also the DICOM accession number. */
                number: string;
                /** Format: date-time */
                ordered_at: string;
                ordered_by_name: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                /** Format: date-time */
                performed_at?: string | null;
                performed_by_name?: string | null;
                performed_note?: string | null;
                priority: components["schemas"]["Priority"];
                report?: null | components["schemas"]["RadiologyReport"];
                sex: components["schemas"]["Sex"];
                status: components["schemas"]["RadiologyStatus"];
                study_instance_uid?: string | null;
                unit_name: string;
                /** @description Opens the study in the facility's PACS viewer, when one is set up. */
                viewer_link?: string | null;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Receivable: {
            items: {
                /** @example 150000.00 */
                amount: string;
                category?: string | null;
                /** Format: uuid */
                collection_id?: string | null;
                collection_number?: string | null;
                debtor: components["schemas"]["Debtor"];
                /** @description The guarantor, the person, the patient or BPJS Kesehatan. */
                debtor_name: string;
                description: string;
                /** Format: date */
                due_on: string;
                /** Format: uuid */
                guarantor_id?: string | null;
                /** Format: uuid */
                id: string;
                /** Format: uuid */
                invoice_id?: string | null;
                invoice_number?: string | null;
                /** Format: date */
                issued_on: string;
                kind: components["schemas"]["ReceivableKind"];
                mrn?: string | null;
                number: string;
                /** @example 150000.00 */
                outstanding: string;
                /** Format: uuid */
                patient_id?: string | null;
                patient_name?: string | null;
                /**
                 * @description Paid or written off so far.
                 * @example 150000.00
                 */
                settled: string;
                status: components["schemas"]["ReceivableStatus"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Referral: {
            items: {
                /** @description `primary_referral` or `hospital_referral`. */
                basis: components["schemas"]["SepBasis"];
                /** Format: date */
                date: string;
                diagnosis_code?: string | null;
                diagnosis_name?: string | null;
                expired: boolean;
                from_code: string;
                from_name: string;
                number: string;
                poli_code?: string | null;
                poli_name?: string | null;
                /**
                 * Format: date
                 * @description A referral is valid for 90 days.
                 */
                valid_until: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_ReportDataset: {
            items: {
                code: string;
                /**
                 * @description What to count by, `day`, `month`, `year`, `weekday` and `hour`
                 *     included.
                 */
                dimensions: components["schemas"]["ReportDimension"][];
                measures: components["schemas"]["ReportMeasure"][];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Role: {
            items: {
                /**
                 * @description Stable code of a system role (`system_admin`, `facility_admin`,
                 *     `staff`); generated for roles made in a facility.
                 */
                code: string;
                /** Format: uuid */
                id: string;
                /** @description System roles exist in every facility and cannot be changed. */
                is_system: boolean;
                name: string;
                permissions: string[];
                /**
                 * Format: int64
                 * @description Users holding this role in the facility.
                 */
                user_count: number;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Room: {
            items: {
                beds: components["schemas"]["Bed"][];
                care_class: components["schemas"]["CareClass"];
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
                sex: components["schemas"]["RoomSex"];
                /**
                 * Format: uuid
                 * @description The ward (a unit of kind inpatient).
                 */
                unit_id: string;
                unit_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Schedule: {
            items: {
                /**
                 * Format: int64
                 * @description Visits already registered on this schedule for the day asked about
                 *     (today by default).
                 */
                booked: number;
                /** @description False when the practitioner was deactivated: the schedule is not bookable. */
                employee_active: boolean;
                /** Format: uuid */
                employee_id: string;
                employee_name: string;
                /** @example 12:00 */
                ends_at: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                /**
                 * Format: int32
                 * @description Patients per session; absent means no limit.
                 */
                quota?: number | null;
                /** @example 08:00 */
                starts_at: string;
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
                /**
                 * Format: int32
                 * @description ISO weekday: 1 is Monday, 7 is Sunday.
                 */
                weekday: number;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SecurityNotification: {
            items: {
                /** Format: date-time */
                created_at: string;
                /** @description `ip` and `user_agent` of the sign-in, where known. */
                details: unknown;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["NotificationKind"];
                /** Format: date-time */
                read_at?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_ServiceLead: {
            items: {
                /** Format: uuid */
                employee_id: string;
                employee_name: string;
                service: components["schemas"]["SupportService"];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_ServiceTicket: {
            items: {
                /** Format: int32 */
                call_count: number;
                /** Format: date-time */
                called_at?: string | null;
                /** @description The counter it was called to, for example "2" (Loket 2). */
                counter?: string | null;
                /** Format: uuid */
                id: string;
                /** Format: date-time */
                issued_at: string;
                mrn?: string | null;
                /** Format: int32 */
                number: number;
                /** @description The visit's patient, when the ticket belongs to a visit. */
                patient_name?: string | null;
                /** @description K-007 for the cashier's seventh number of the day. */
                queue_code: string;
                /** Format: date-time */
                served_at?: string | null;
                /** @description `kiosk` or `staff`. */
                source: string;
                status: components["schemas"]["TicketStatus"];
                /** Format: date */
                ticket_date: string;
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
                /** Format: uuid */
                visit_id?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SessionInfo: {
            items: {
                /** Format: date-time */
                created_at: string;
                /** @description The session making this request. */
                current: boolean;
                /** Format: uuid */
                id: string;
                ip?: string | null;
                kind: components["schemas"]["ClientKind"];
                /** Format: date-time */
                last_seen_at: string;
                user_agent?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Shift: {
            items: {
                code: string;
                /**
                 * @description Ends the next day when it is not after the start.
                 * @example 14:00
                 */
                ends_at: string;
                /** Format: int32 */
                grace_minutes: number;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
                /** @example 07:00 */
                starts_at: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SsoClient: {
            items: {
                client_id: string;
                /** @description True when the application authenticates with a secret. */
                confidential: boolean;
                /** Format: date-time */
                created_at: string;
                /** @description The hospital's own application: no consent page is shown. */
                first_party: boolean;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
                redirect_uris: string[];
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SsoIdentity: {
            items: {
                /** @description Verified e-mail address from the provider, if it gave one. */
                email?: string | null;
                issuer: string;
                /** Format: date-time */
                last_used_at?: string | null;
                /** Format: date-time */
                linked_at: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_StockDocumentEntry: {
            items: {
                /** Format: date-time */
                created_at: string;
                /** Format: uuid */
                id: string;
                /** Format: int64 */
                item_count: number;
                kind: components["schemas"]["StockDocument"];
                note?: string | null;
                number: string;
                /** @description The supplier of a receipt, or the store a transfer went to. */
                other_name?: string | null;
                /** @description The supplier's invoice number of a receipt. */
                reference?: string | null;
                /** @description The receiving store; for a transfer, the store it left. */
                store_name: string;
                user_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_StockLine: {
            items: {
                code: string;
                /** Format: uuid */
                drug_id: string;
                /**
                 * @description Stock of expired batches, still on the shelf until counted out.
                 * @example 0
                 */
                expired: string;
                /** @description At or below the minimum stock. */
                low: boolean;
                /** @example 100 */
                min_stock: string;
                name: string;
                /** Format: date */
                nearest_expiry?: string | null;
                /**
                 * @description Usable stock: batches that have not expired.
                 * @example 120
                 */
                quantity: string;
                strength?: string | null;
                unit: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_StockLot: {
            items: {
                /** Format: uuid */
                batch_id: string;
                batch_no: string;
                expired: boolean;
                /** Format: date */
                expiry_date: string;
                /** @example 40 */
                quantity: string;
                /** Format: uuid */
                store_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Store: {
            items: {
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["StoreKind"];
                name: string;
                /** @description The outpatient pharmacy dispenses from this store. */
                serves_outpatient: boolean;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Study: {
            items: {
                /** Format: int32 */
                age_years: number;
                cancelled_reason?: string | null;
                clinical_note?: string | null;
                draft?: null | components["schemas"]["StudyReport"];
                /** @description Released reports it replaced, newest first. */
                earlier_reports: components["schemas"]["StudyReport"][];
                exam_name: string;
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["StudyKind"];
                method?: string | null;
                mrn: string;
                number: string;
                /** Format: date-time */
                ordered_at: string;
                ordered_by_name: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                preparation?: string | null;
                priority: components["schemas"]["Priority"];
                /** Format: date-time */
                received_at?: string | null;
                received_by_name?: string | null;
                received_note?: string | null;
                report?: null | components["schemas"]["StudyReport"];
                sex: components["schemas"]["Sex"];
                site?: string | null;
                specimen: string;
                status: components["schemas"]["StudyStatus"];
                unit_name: string;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_StudyExam: {
            items: {
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["StudyKind"];
                name: string;
                /** Format: uuid */
                tariff_id?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Submission: {
            items: {
                /** Format: int32 */
                attempts: number;
                /** @description SATUSEHAT's own answer, for the operator. */
                detail?: string | null;
                encounter_id?: string | null;
                mrn: string;
                patient_name: string;
                problem?: null | components["schemas"]["SubmissionProblem"];
                queue_code: string;
                /** Format: date-time */
                queued_at: string;
                /** Format: date-time */
                sent_at?: string | null;
                status: components["schemas"]["SubmissionStatus"];
                unit_name: string;
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Supplier: {
            items: {
                address?: string | null;
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
                /**
                 * Format: int32
                 * @description Days to pay an invoice.
                 */
                payment_days: number;
                phone?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SupplyDocumentEntry: {
            items: {
                created_by_name: string;
                /** Format: date */
                document_date: string;
                domain: components["schemas"]["SupplyDomain"];
                /** Format: uuid */
                id: string;
                kind: components["schemas"]["SupplyDocumentKind"];
                number: string;
                reference_no?: string | null;
                status: components["schemas"]["SupplyStatus"];
                supplier_name?: string | null;
                total: string;
                unit_name?: string | null;
                urgent: boolean;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SupplyItem: {
            items: {
                code: string;
                domain: components["schemas"]["SupplyDomain"];
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind?: string | null;
                min_stock: string;
                name: string;
                quantity: string;
                unit: string;
                /** @description Average purchase price of the stock. */
                unit_cost: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SupplyMovement: {
            items: {
                balance_after: string;
                /** Format: date-time */
                created_at: string;
                /** Format: uuid */
                document_id: string;
                document_kind: components["schemas"]["SupplyDocumentKind"];
                number: string;
                quantity: string;
                supplier_name?: string | null;
                unit_cost: string;
                unit_name?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_SurgeryBooking: {
            items: {
                /** Format: int32 */
                age_years: number;
                anaesthesia: components["schemas"]["Anaesthesia"];
                /** Format: uuid */
                anaesthetist_id?: string | null;
                anaesthetist_name?: string | null;
                /** Format: int32 */
                asa_class?: number | null;
                asa_emergency: boolean;
                /** Format: date */
                birth_date: string;
                cancelled_reason?: string | null;
                /** @description The phases recorded so far, in order. */
                checklist: components["schemas"]["ChecklistEntry"][];
                diagnosis: string;
                /** Format: date-time */
                ended_at?: string | null;
                /** Format: int32 */
                expected_minutes: number;
                /** Format: uuid */
                id: string;
                mrn: string;
                note?: string | null;
                /** @description OK-2026-000001. */
                number: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                planned_procedure: string;
                report?: null | components["schemas"]["OperationReport"];
                /** Format: date-time */
                scheduled_at: string;
                sex: components["schemas"]["Sex"];
                /** Format: date-time */
                started_at?: string | null;
                status: components["schemas"]["BookingStatus"];
                /** Format: uuid */
                surgeon_id: string;
                surgeon_name: string;
                /** Format: uuid */
                tariff_id?: string | null;
                tariff_name?: string | null;
                /** Format: uuid */
                theatre_id: string;
                theatre_name: string;
                /** @description Where the patient comes from: the ward, the emergency room or a clinic. */
                unit_name: string;
                urgency: components["schemas"]["Urgency"];
                /** Format: uuid */
                visit_id: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Tariff: {
            items: {
                /**
                 * @description Rupiah as a decimal string with two places, for example "150000.00".
                 * @example 150000.00
                 */
                amount: string;
                code: string;
                /** Format: uuid */
                facility_id: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Theatre: {
            items: {
                code: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Unit: {
            items: {
                call_voice: components["schemas"]["CallVoice"];
                code: string;
                /** Format: uuid */
                facility_id: string;
                /** Format: uuid */
                id: string;
                is_active: boolean;
                kind: components["schemas"]["UnitKind"];
                name: string;
                /** @description Prefix of queue numbers (PD gives PD-001). Empty: the letters of the code. */
                queue_prefix?: string | null;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_UnitTariff: {
            items: {
                /** Format: uuid */
                consultation_tariff_id?: string | null;
                /** Format: uuid */
                registration_tariff_id?: string | null;
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_Visit: {
            items: {
                /**
                 * Format: int32
                 * @description Age in whole years on the visit date.
                 */
                age_years: number;
                /** Format: int32 */
                call_count: number;
                /** Format: date-time */
                called_at?: string | null;
                cancelled_reason?: string | null;
                /** Format: date-time */
                exam_started_at?: string | null;
                /** Format: date-time */
                finished_at?: string | null;
                /** Format: uuid */
                id: string;
                mrn: string;
                /** Format: uuid */
                patient_id: string;
                patient_name: string;
                payer: components["schemas"]["Payer"];
                /** Format: uuid */
                practitioner_id?: string | null;
                practitioner_name?: string | null;
                /** @description For example PD-015. */
                queue_code: string;
                /** Format: int32 */
                queue_number: number;
                /** Format: date-time */
                registered_at: string;
                /** Format: uuid */
                schedule_id?: string | null;
                sex: components["schemas"]["Sex"];
                source: components["schemas"]["VisitSource"];
                status: components["schemas"]["VisitStatus"];
                /** Format: uuid */
                unit_id: string;
                unit_name: string;
                /** Format: date */
                visit_date: string;
            }[];
        };
        /** @description Wrapper for list responses, leaving room for a cursor later. */
        List_VitalSigns: {
            items: {
                /**
                 * Format: double
                 * @description Body mass index from weight and height, when both are known.
                 */
                bmi?: number | null;
                /** Format: int32 */
                diastolic?: number | null;
                height?: string | null;
                /** Format: uuid */
                id: string;
                /** @description False when a later entry corrected this one. */
                is_current: boolean;
                note?: string | null;
                /** Format: int32 */
                oxygen_saturation?: number | null;
                /** Format: int32 */
                pain_score?: number | null;
                /** Format: int32 */
                pulse?: number | null;
                /** Format: date-time */
                recorded_at: string;
                recorded_by_name: string;
                /** Format: int32 */
                respiratory_rate?: number | null;
                /** Format: int32 */
                systolic?: number | null;
                temperature?: string | null;
                /** Format: uuid */
                visit_id: string;
                weight?: string | null;
            }[];
        };
        LocationInput: {
            /** @description The SATUSEHAT Location id of the polyclinic; empty to clear it. */
            location_id?: string | null;
        };
        /**
         * @description Invoices a supplier handed in at one time.
         * @enum {string}
         */
        LodgingStatus: "lodged" | "validated" | "rejected";
        LoginRequest: {
            password: string;
            username: string;
        };
        LoginResponse: {
            /**
             * @description Native clients only (`X-Rosela-Client: native`); browsers get a
             *     cookie instead and these fields are absent. Send it as
             *     `Authorization: Bearer`. While `status` is `mfa_required` it only
             *     works for `/auth/mfa/verify`.
             */
            access_token?: string | null;
            /**
             * @description Send this value in the `X-CSRF-Token` header on every request that
             *     changes data while using the session cookie.
             */
            csrf_token: string;
            /**
             * @description Native clients only, when the request had no `X-Rosela-Device`
             *     header: a new device ID to store and send from now on.
             */
            device_id?: string | null;
            /**
             * Format: int64
             * @description Native clients only: seconds until the access token expires.
             */
            expires_in?: number | null;
            /**
             * @description While `status` is `mfa_required`: the second factors this account
             *     can use, the preferred one first.
             */
            mfa_methods?: components["schemas"]["MfaMethod"][] | null;
            /**
             * @description Native clients only, after a completed sign-in. Exchange it at
             *     `/auth/refresh` for a new pair before the access token expires. Each
             *     refresh token works once; using one twice ends the session.
             */
            refresh_token?: string | null;
            status: components["schemas"]["LoginStatus"];
        };
        /** @enum {string} */
        LoginStatus: "ok" | "mfa_required";
        /** @enum {string} */
        MaritalStatus: "single" | "married" | "divorced" | "widowed";
        MatchInput: {
            /**
             * Format: uuid
             * @description The bank payment the line belongs to; none removes the match.
             */
            request_id?: string | null;
        };
        Me: {
            csrf_token: string;
            display_name: string;
            facilities: components["schemas"]["MyFacility"][];
            mfa_enabled: boolean;
            /**
             * @description The password was set by an admin and must be changed before anything
             *     else; until then the account has no permissions.
             */
            must_change_password: boolean;
            /** @description Passkeys are configured on this installation. */
            passkeys_available: boolean;
            /**
             * Format: uuid
             * @description The session of this request; `session.ended` events name it.
             */
            session_id: string;
            /** @description An authenticator app is set up (as the only or a fallback factor). */
            totp_enabled: boolean;
            /** Format: uuid */
            user_id: string;
            username: string;
        };
        /** @enum {string} */
        Meal: "breakfast" | "lunch" | "dinner";
        MealListEntry: {
            /** Format: int32 */
            age_years: number;
            /** @description The latest screening found a risk of malnutrition. */
            at_risk: boolean;
            bed_code?: string | null;
            /**
             * Format: uuid
             * @description The diet in force for this meal; none when nothing was ordered yet.
             */
            diet_id?: string | null;
            diet_kind?: null | components["schemas"]["DietKind"];
            diet_name?: string | null;
            diet_note?: string | null;
            intake?: null | components["schemas"]["Intake"];
            mrn: string;
            patient_name: string;
            restrictions?: string | null;
            room_name?: string | null;
            /** Format: date-time */
            served_at?: string | null;
            sex: components["schemas"]["Sex"];
            status?: null | components["schemas"]["MealStatus"];
            /** Format: uuid */
            visit_id: string;
            ward_name: string;
        };
        MealRecord: {
            /** Format: date */
            day: string;
            diet_name: string;
            intake?: null | components["schemas"]["Intake"];
            meal: components["schemas"]["Meal"];
            /** Format: date-time */
            served_at: string;
            status: components["schemas"]["MealStatus"];
        };
        /** @enum {string} */
        MealStatus: "served" | "refused" | "not_served";
        /** @enum {string} */
        MfaMethod: "passkey" | "totp" | "recovery_code";
        MfaMethods: {
            /**
             * @description CSRF token of the waiting session, for the second-factor requests of
             *     a browser that arrived by a redirect (single sign-on).
             */
            csrf_token: string;
            /** @description The second factors of the account waiting to sign in, preferred first. */
            mfa_methods: components["schemas"]["MfaMethod"][];
        };
        MfaVerifyRequest: {
            /** @description Six-digit TOTP code or a recovery code (`xxxx-xxxx-xxxx`). */
            code: string;
        };
        /** @description Names used in earlier reports, to offer while typing. */
        MicrobiologyTerms: {
            antibiotics: string[];
            organisms: string[];
        };
        /**
         * @description DICOM modality codes the facility orders by.
         * @enum {string}
         */
        Modality: "CR" | "DX" | "CT" | "MR" | "US" | "MG" | "FL" | "OT";
        /**
         * @description Money that is taken or given at a counter by hand.
         * @enum {string}
         */
        MoneyMethod: "cash" | "edc" | "transfer";
        /**
         * @description Which patients a morbidity report covers.
         * @enum {string}
         */
        MorbidityCare: "inpatient" | "outpatient";
        MorbidityReport: {
            age_groups: components["schemas"]["AgeGroup"][];
            care: components["schemas"]["MorbidityCare"];
            /** Format: date */
            from: string;
            /** @description Codes by number of cases, most first. */
            rows: components["schemas"]["MorbidityRow"][];
            /** Format: date */
            to: string;
        };
        MorbidityRow: {
            /** @description Cases per age group, in the order of `age_groups`. */
            by_age: number[];
            code: string;
            /**
             * Format: int64
             * @description Inpatients who died (always 0 for outpatients).
             */
            died: number;
            display: string;
            /** Format: int64 */
            female: number;
            /** Format: int64 */
            male: number;
            /** Format: int64 */
            total: number;
        };
        /**
         * @description One line of the stock ledger (kartu stok).
         * @enum {string}
         */
        MovementKind: "receipt" | "transfer_out" | "transfer_in" | "dispense" | "adjustment";
        /**
         * @description What the signed-in employee sees: today's shift, the attendance they
         *     have not clocked out of, recent attendance and their leave.
         */
        MyAttendance: {
            annual_leave: components["schemas"]["AnnualLeaveBalance"];
            employee: components["schemas"]["StaffMember"];
            leave: components["schemas"]["Leave"][];
            open?: null | components["schemas"]["Attendance"];
            recent: components["schemas"]["Attendance"][];
            shifts: components["schemas"]["Shift"][];
            /** Format: date */
            today: string;
            today_shift?: null | components["schemas"]["Shift"];
            upcoming: components["schemas"]["RosterEntry"][];
        };
        MyFacility: {
            facility: components["schemas"]["Facility"];
            permissions: string[];
            /** @description Names of the user's roles here, for display. */
            roles: string[];
        };
        NewAdmin: {
            display_name: string;
            password: string;
            username: string;
        };
        NewDevice: {
            kind: components["schemas"]["DeviceKind"];
            mode?: components["schemas"]["DeviceMode"];
            name: string;
            /** @description The units it serves. Empty or left out: every unit. */
            unit_ids?: string[];
        };
        NewEmployee: {
            employee_number: string;
            full_name: string;
            nik?: string | null;
            practitioner_kind?: null | components["schemas"]["PractitionerKind"];
            profession: string;
        };
        NewFacility: {
            code: string;
            kind: components["schemas"]["FacilityKind"];
            name: string;
            province?: string | null;
            regency?: string | null;
            time_zone?: null | components["schemas"]["FacilityTimeZone"];
        };
        NewSchedule: {
            /** Format: uuid */
            employee_id: string;
            /** @example 12:00 */
            ends_at: string;
            /** Format: int32 */
            quota?: number | null;
            /** @example 08:00 */
            starts_at: string;
            /** Format: uuid */
            unit_id: string;
            /** Format: int32 */
            weekday: number;
        };
        NewServiceTicket: {
            /** Format: uuid */
            unit_id: string;
            /**
             * Format: uuid
             * @description The visit the patient came for, when known.
             */
            visit_id?: string | null;
        };
        NewTariff: {
            /** @example 150000.00 */
            amount: string;
            code: string;
            name: string;
        };
        NewUnit: {
            call_voice?: components["schemas"]["CallVoice"];
            code: string;
            kind: components["schemas"]["UnitKind"];
            name: string;
            /** @description One to four capital letters. */
            queue_prefix?: string | null;
        };
        NewUser: {
            display_name: string;
            /** Format: uuid */
            employee_id?: string | null;
            role_ids: string[];
            /** @description Given to the user in person; they must change it at first sign-in. */
            temporary_password: string;
            username: string;
        };
        NewVisit: {
            /** Format: uuid */
            patient_id: string;
            payer?: components["schemas"]["Payer"];
            /**
             * Format: uuid
             * @description A practitioner without a schedule (walk-in clinics).
             */
            practitioner_id?: string | null;
            /**
             * Format: uuid
             * @description The practice schedule chosen; sets the practitioner and counts
             *     against its quota.
             */
            schedule_id?: string | null;
            /**
             * Format: uuid
             * @description An outpatient unit (polyclinic).
             */
            unit_id: string;
        };
        /**
         * @description Why a patient has no NIK on record.
         * @enum {string}
         */
        NikAbsentReason: "newborn" | "foreign_national" | "unidentified" | "not_recorded";
        Note: {
            assessment?: string | null;
            author_name: string;
            /** @description The author's practitioner kind (doctor, nurse, ...), if any. */
            author_profession?: string | null;
            correction_reason?: string | null;
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /** @description True for the signed-in user's own notes. */
            is_mine: boolean;
            objective?: string | null;
            plan?: string | null;
            /**
             * Format: uuid
             * @description Set when a later note corrected this one.
             */
            replaced_by?: string | null;
            /**
             * Format: uuid
             * @description The note this one corrects.
             */
            replaces?: string | null;
            /** Format: date-time */
            signed_at?: string | null;
            status: components["schemas"]["NoteStatus"];
            subjective?: string | null;
            /** Format: date-time */
            updated_at: string;
            /** Format: uuid */
            visit_id: string;
        };
        NoteCorrection: components["schemas"]["NoteInput"] & {
            reason: string;
        };
        /** @description SOAP text of a note. Empty parts may be left out. */
        NoteInput: {
            assessment?: string | null;
            objective?: string | null;
            plan?: string | null;
            subjective?: string | null;
        };
        /** @enum {string} */
        NoteStatus: "draft" | "signed";
        /** @enum {string} */
        NotificationKind: "new_device_login" | "refresh_token_reused" | "account_locked" | "password_changed" | "password_reset";
        /** @description Everything nutrition knows of one stay. */
        NutritionRecord: {
            care_notes: components["schemas"]["CareNote"][];
            meals: components["schemas"]["MealRecord"][];
            /** @description Newest start first; the first one that has started is in force. */
            orders: components["schemas"]["DietOrder"][];
            screenings: components["schemas"]["Screening"][];
            /** Format: uuid */
            visit_id: string;
        };
        OpenShiftInput: {
            /** @example 150000.00 */
            opening_cash: string;
        };
        OperationReport: {
            author_name: string;
            /** Format: int32 */
            blood_loss_ml?: number | null;
            complications?: string | null;
            findings?: string | null;
            implant?: string | null;
            postoperative_diagnosis: string;
            preoperative_diagnosis: string;
            procedure_performed: string;
            specimen?: string | null;
            /** Format: date-time */
            written_at: string;
        };
        OperationReportInput: {
            /** Format: int32 */
            blood_loss_ml?: number | null;
            complications?: string | null;
            findings?: string | null;
            implant?: string | null;
            postoperative_diagnosis: string;
            preoperative_diagnosis: string;
            procedure_performed: string;
            specimen?: string | null;
        };
        OutpatientReport: {
            /** Format: date */
            from: string;
            /** Format: int64 */
            new_patients: number;
            /** Format: int64 */
            returning: number;
            /** Format: date */
            to: string;
            /** Format: int64 */
            total: number;
            units: components["schemas"]["UnitVisits"][];
        };
        /** @description The part of an invoice that stays owed. */
        OwedInput: {
            /** @example 150000.00 */
            amount: string;
            /**
             * Format: date
             * @description By default the guarantor's payment days from today, 30 for a patient.
             */
            due_on?: string | null;
            /**
             * Format: uuid
             * @description Who owes it; the patient when empty.
             */
            guarantor_id?: string | null;
        };
        PairRequest: {
            pairing_code: string;
        };
        Participant: {
            active: boolean;
            birth_date?: string | null;
            card_number: string;
            class_code?: string | null;
            class_name?: string | null;
            kind?: string | null;
            name: string;
            nik?: string | null;
            phone?: string | null;
            primary_care_code?: string | null;
            primary_care_name?: string | null;
            /** @description `L` or `P`, as BPJS gives it. */
            sex?: string | null;
            /** @description BPJS's own words for the status, such as AKTIF. */
            status: string;
        };
        PasskeyAdded: {
            passkey: components["schemas"]["PasskeyInfo"];
            /**
             * @description Present when this passkey turned two-step verification on: ten
             *     one-time recovery codes, shown once.
             */
            recovery_codes?: string[] | null;
        };
        PasskeyInfo: {
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /** Format: date-time */
            last_used_at?: string | null;
            name: string;
        };
        PasskeyLoginRequest: {
            /** @description The `PublicKeyCredential` from `navigator.credentials.get()`, as JSON. */
            credential: unknown;
        };
        /**
         * @description Options for `navigator.credentials.create()` or `.get()`, in the WebAuthn
         *     JSON form (binary values as base64url).
         */
        PasskeyOptions: {
            options: unknown;
        };
        PasskeyRegisterRequest: {
            /** @description The `PublicKeyCredential` from `navigator.credentials.create()`, as JSON. */
            credential: unknown;
            /** @description A name the user recognises, for example "Laptop poli". */
            name: string;
        };
        PasswordChange: {
            current_password: string;
            new_password: string;
        };
        PasswordReset: {
            temporary_password: string;
        };
        Patient: {
            address?: string | null;
            /** Format: date */
            birth_date: string;
            birth_place?: string | null;
            /** Format: date-time */
            created_at: string;
            district?: string | null;
            education?: null | components["schemas"]["Education"];
            emergency_name?: string | null;
            emergency_phone?: string | null;
            full_name: string;
            /** Format: uuid */
            id: string;
            /** @description SATUSEHAT patient ID, once found. */
            ihs_number?: string | null;
            marital_status?: null | components["schemas"]["MaritalStatus"];
            mother_name?: string | null;
            mrn: string;
            nik?: string | null;
            nik_absent_reason?: null | components["schemas"]["NikAbsentReason"];
            occupation?: string | null;
            other_identifier?: string | null;
            phone?: string | null;
            province?: string | null;
            regency?: string | null;
            religion?: null | components["schemas"]["Religion"];
            sex: components["schemas"]["Sex"];
            /** Format: date-time */
            updated_at: string;
            village?: string | null;
        };
        /** @description A patient's deposit with everything that happened to it. */
        PatientDeposit: {
            /** @example 150000.00 */
            balance: string;
            entries: components["schemas"]["Deposit"][];
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
        };
        /**
         * @description What registration staff fill in. Identity follows Permenkes 24/2022
         *     article 14: a NIK, or the reason there is none.
         */
        PatientInput: {
            address?: string | null;
            /**
             * Format: date
             * @example 1972-03-14
             */
            birth_date: string;
            birth_place?: string | null;
            district?: string | null;
            education?: null | components["schemas"]["Education"];
            emergency_name?: string | null;
            emergency_phone?: string | null;
            full_name: string;
            marital_status?: null | components["schemas"]["MaritalStatus"];
            mother_name?: string | null;
            nik?: string | null;
            nik_absent_reason?: null | components["schemas"]["NikAbsentReason"];
            occupation?: string | null;
            /** @description Passport number of a foreign national. */
            other_identifier?: string | null;
            phone?: string | null;
            province?: string | null;
            regency?: string | null;
            religion?: null | components["schemas"]["Religion"];
            sex: components["schemas"]["Sex"];
            village?: string | null;
        };
        /** @description The reference for some patients: a sex, an age, or both. */
        PatientRange: {
            age_unit: components["schemas"]["AgeUnit"];
            /**
             * Format: int32
             * @description The first age that is too old for it.
             */
            below_age?: number | null;
            critical_high?: string | null;
            critical_low?: string | null;
            /**
             * Format: int32
             * @description The youngest age it holds for.
             */
            from_age?: number | null;
            /** @example 16 */
            high?: string | null;
            /** @example 12 */
            low?: string | null;
            sex?: null | components["schemas"]["Sex"];
            /** @description The reference of a text result, or a remark on the range. */
            text?: string | null;
        };
        /**
         * @description A search result. The NIK is masked to its last four digits; open the
         *     patient for the full record (that view is recorded in the audit log).
         */
        PatientSummary: {
            address?: string | null;
            /** Format: date */
            birth_date: string;
            full_name: string;
            /** Format: uuid */
            id: string;
            mrn: string;
            /** @example ************0001 */
            nik_masked?: string | null;
            sex: components["schemas"]["Sex"];
        };
        /** @description A debt to a supplier or a creditor. */
        Payable: {
            /** @example 150000.00 */
            amount: string;
            /** Format: uuid */
            creditor_id?: string | null;
            description: string;
            domain?: null | components["schemas"]["PurchaseDomain"];
            /** Format: date */
            due_on: string;
            /** Format: uuid */
            id: string;
            invoice_no?: string | null;
            /** Format: date */
            issued_on: string;
            kind: components["schemas"]["PayableKind"];
            /** Format: uuid */
            lodging_id?: string | null;
            lodging_number?: string | null;
            lodging_status?: null | components["schemas"]["LodgingStatus"];
            number: string;
            /** @example 150000.00 */
            outstanding: string;
            overdue: boolean;
            owed_to: string;
            /** @description The goods receipt it follows from. */
            receipt_number?: string | null;
            /** @example 150000.00 */
            settled: string;
            status: components["schemas"]["PayableStatus"];
            /** Format: uuid */
            supplier_id?: string | null;
        };
        /** @description Corrects an open debt, such as after the supplier's invoice came with tax. */
        PayableChangeInput: {
            /** @example 150000.00 */
            amount: string;
            /** Format: date */
            due_on: string;
            invoice_no?: string | null;
        };
        PayableDetail: {
            payable: components["schemas"]["Payable"];
            payments: components["schemas"]["PayablePayment"][];
        };
        /** @description A debt that does not come from a goods receipt. */
        PayableInput: {
            /**
             * Format: uuid
             * @description What it is booked on: the cash account that got a loan, or the expense. A purchase uses its posting rule when left out.
             */
            account_id?: string | null;
            /** @example 150000.00 */
            amount: string;
            /**
             * Format: uuid
             * @description Required for anything else.
             */
            creditor_id?: string | null;
            description: string;
            domain?: null | components["schemas"]["PurchaseDomain"];
            /**
             * Format: date
             * @description Follows the supplier's terms when left out.
             */
            due_on?: string | null;
            invoice_no?: string | null;
            /**
             * Format: date
             * @description Today when left out.
             */
            issued_on?: string | null;
            kind: components["schemas"]["PayableKind"];
            /**
             * Format: uuid
             * @description Required for a purchase.
             */
            supplier_id?: string | null;
        };
        /** @enum {string} */
        PayableKind: "purchase" | "loan" | "expense";
        PayablePayment: {
            /** @description The account it was paid from, when not that of the method. */
            account_name?: string | null;
            /** @example 150000.00 */
            amount: string;
            /** @example 150000.00 */
            deduction: string;
            /** Format: uuid */
            id: string;
            invoice_no?: string | null;
            method: components["schemas"]["PayMethod"];
            note?: string | null;
            /** @description Payments made at one time share their number. */
            number: string;
            owed_to: string;
            paid_by_name: string;
            /** Format: date */
            paid_on: string;
            /** Format: uuid */
            payable_id: string;
            payable_number: string;
            reference?: string | null;
        };
        /** @description One payment for one or more debts to the same supplier or creditor. */
        PayablePaymentInput: {
            /**
             * Format: uuid
             * @description The cash account it is paid from; that of the method's posting rule when left out.
             */
            account_id?: string | null;
            lines?: components["schemas"]["PayablePaymentLine"][];
            method: components["schemas"]["PayMethod"];
            note?: string | null;
            /**
             * Format: date
             * @description Today when left out.
             */
            paid_on?: string | null;
            /** @description Required for a transfer. */
            reference?: string | null;
        };
        PayablePaymentLine: {
            /** @example 150000.00 */
            amount: string;
            /**
             * @description What the supplier let off: a discount, or goods sent back.
             * @example 150000.00
             */
            deduction?: string | null;
            /** Format: uuid */
            payable_id: string;
        };
        /** @enum {string} */
        PayableStatus: "open" | "settled" | "void";
        PayableVoid: {
            reason: string;
        };
        /**
         * @description Who pays: the patient, or BPJS Kesehatan (JKN) under a SEP.
         * @enum {string}
         */
        Payer: "self_pay" | "bpjs";
        Payment: {
            /** @example 409000.00 */
            amount: string;
            /**
             * @description The virtual account number or QRIS reference of a bank payment, or
             *     what the cashier noted of a transfer.
             */
            bank_reference?: string | null;
            /** @example 91000.00 */
            change?: string | null;
            /**
             * @description The part the patient's deposit covered.
             * @example 0.00
             */
            deposit_amount: string;
            edc_reference?: string | null;
            method: components["schemas"]["PaymentMethod"];
            /**
             * @description The part that stays owed.
             * @example 0.00
             */
            receivable_amount: string;
            /** Format: date-time */
            received_at: string;
            receiver_name: string;
            /** @example 500000.00 */
            tendered?: string | null;
        };
        PaymentGatewayInput: {
            account_no?: string;
            bank_name: string;
            base_url: string;
            channel_id: string;
            client_key: string;
            /** @description Empty keeps the stored value. */
            client_secret?: string | null;
            enabled: boolean;
            merchant_id?: string;
            /** @description Empty keeps the stored value. */
            notify_secret?: string | null;
            partner_service_id: string;
            /** @description PKCS#8 PEM; empty keeps the stored key. */
            private_key?: string | null;
            qris_enabled: boolean;
            va_enabled: boolean;
            /** Format: int32 */
            valid_minutes: number;
        };
        PaymentGatewaySettings: {
            account_no: string;
            bank_name: string;
            base_url: string;
            channel_id: string;
            client_key: string;
            configured: boolean;
            enabled: boolean;
            has_client_secret: boolean;
            has_notify_secret: boolean;
            has_private_key: boolean;
            merchant_id: string;
            /** @description Where the bank sends its notifications, relative to Rosela's address. */
            notify_path: string;
            /** @description The bank's prefix of the facility's virtual accounts. */
            partner_service_id: string;
            qris_enabled: boolean;
            /** Format: date-time */
            updated_at?: string | null;
            va_enabled: boolean;
            /** Format: int32 */
            valid_minutes: number;
        };
        /**
         * @description Payment in full. The patient's deposit may cover a part and a part may
         *     stay owed; the method is for the rest and is ignored when nothing is
         *     left. Cash needs what the patient handed over; a card needs
         *     the approval code the EDC terminal printed (never the card number).
         */
        PaymentInput: {
            /** @description The reference of a transfer the cashier saw on the bank account. */
            bank_reference?: string | null;
            /** @example 100000.00 */
            deposit_amount?: string | null;
            edc_reference?: string | null;
            /**
             * @description The total the cashier showed the patient; payment stops if the
             *     invoice changed since.
             * @example 409000.00
             */
            expected_total: string;
            method: components["schemas"]["PaymentMethod"];
            receivable?: null | components["schemas"]["OwedInput"];
            /** @example 500000 */
            tendered?: string | null;
        };
        /** @enum {string} */
        PaymentMethod: "cash" | "edc" | "bpjs" | "virtual_account" | "qris" | "transfer" | "deposit" | "receivable";
        /**
         * @description How the facility pays.
         * @enum {string}
         */
        PayMethod: "cash" | "transfer";
        /**
         * @description An emergency patient whose disposition was "admitted" and who has no
         *     bed yet.
         */
        PendingAdmission: {
            /** @description The ward the emergency doctor wrote down. */
            destination?: string | null;
            /** @description The primary diagnosis of the emergency visit, if any. */
            diagnosis?: string | null;
            /** Format: date-time */
            disposition_at: string;
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            payer: components["schemas"]["Payer"];
            /** Format: uuid */
            practitioner_id?: string | null;
            practitioner_name?: string | null;
            sex: components["schemas"]["Sex"];
            /** Format: uuid */
            visit_id: string;
        };
        PendingPosting: {
            /** @description `paid` or `void` for an invoice, otherwise the kind of journal. */
            event: string;
            /**
             * Format: uuid
             * @description The invoice, or the deposit or receivable.
             */
            invoice_id: string;
            /** @description The invoice's number, or a description of what waits. */
            invoice_number: string;
            /** Format: date-time */
            noted_at: string;
            /** @description The posting rule key that is missing. */
            reason: string;
        };
        PerformInput: {
            /** @description Contrast, exposure or anything the radiologist should know. */
            note?: string | null;
            /** @description DICOM Study Instance UID, when the modality or PACS shows it. */
            study_instance_uid?: string | null;
        };
        Permission: {
            code: string;
            /** @description English description from the catalogue; clients show their own text. */
            description: string;
        };
        /** @description A prescription in the pharmacy's work list. */
        PharmacyEntry: {
            /** Format: int32 */
            age_years: number;
            /** Format: date-time */
            dispensed_at?: string | null;
            /** Format: int64 */
            item_count: number;
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            prescriber_name: string;
            /** Format: uuid */
            prescription_id: string;
            queue_code: string;
            /** Format: date-time */
            reviewed_at?: string | null;
            sex: components["schemas"]["Sex"];
            status: components["schemas"]["PrescriptionStatus"];
            /** Format: date-time */
            submitted_at?: string | null;
            unit_name: string;
            /** Format: uuid */
            visit_id: string;
        };
        /** @description What the pharmacist sees of a prescription. */
        PharmacyPrescription: {
            allergies: components["schemas"]["Allergy"][];
            /** @description Diagnoses still in force, for the clinical check. */
            diagnoses: components["schemas"]["Diagnosis"][];
            dispense?: null | components["schemas"]["Dispense"];
            entry: components["schemas"]["PharmacyEntry"];
            patient: components["schemas"]["PatientSummary"];
            prescription: components["schemas"]["Prescription"];
            /** @description Current price of each drug, by drug id, for the handover total. */
            prices: components["schemas"]["DrugPrice"][];
            review?: null | components["schemas"]["PrescriptionReview"];
        };
        /** @description A phrase or template that the facility keeps for its forms. */
        Phrase: {
            /** @description The text of a template; a phrase is its title. */
            body?: string | null;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            /** @description `nursing_adult`, `radiology_report`, `education` and so on. */
            list: string;
            /**
             * Format: uuid
             * @description The nursing problem that a plan belongs to.
             */
            parent_id?: string | null;
            title: string;
        };
        PhraseInput: {
            body?: string | null;
            is_active?: boolean;
            /** @description List and parent are ignored when changing a phrase. */
            list: string;
            /** Format: uuid */
            parent_id?: string | null;
            title: string;
        };
        PivotFilter: {
            dimension: string;
            /** @description Records with one of these; `null` for not recorded. */
            values: (string | null)[];
        };
        PivotQuery: {
            /** @description A column for each value; without it a column for each measure. */
            column?: string | null;
            dataset: string;
            filters?: components["schemas"]["PivotFilter"][];
            /** Format: date */
            from: string;
            /** @description Up to eight, or exactly one together with `column`. */
            measures: string[];
            /** @description Up to five dimensions; a row for each combination. */
            rows?: string[];
            /** Format: date */
            to: string;
            /**
             * Format: int32
             * @description Only the first rows, the largest first unless rows have an order of
             *     their own.
             */
            top?: number | null;
        };
        PivotReport: {
            /** @description Values of the column dimension, or the measures. */
            columns: (string | null)[];
            /**
             * Format: int64
             * @description Rows there are without `top`.
             */
            row_count: number;
            rows: components["schemas"]["PivotRow"][];
            /**
             * Format: double
             * @description The total over all rows and columns.
             */
            total?: number | null;
            /** @description Totals over all rows, also those that `top` leaves out. */
            totals: (number | null)[];
        };
        PivotRow: {
            /** @description One value for each dimension of the rows; `null` for not recorded. */
            labels: (string | null)[];
            /**
             * Format: double
             * @description Over all columns. Not a sum where records count under several
             *     columns or the measure is an average.
             */
            total?: number | null;
            /** @description One for each column. */
            values: (number | null)[];
        };
        PortalAccess: {
            /** Format: date-time */
            activated_at?: string | null;
            /** Format: date-time */
            code_expires_at?: string | null;
            /** Format: date-time */
            invited_at?: string | null;
            /** Format: date-time */
            last_login_at?: string | null;
            status?: null | components["schemas"]["PortalStatus"];
        };
        PortalActivateInput: {
            /** Format: date */
            birth_date: string;
            code: string;
            /** Format: uuid */
            facility_id: string;
            /** @description Medical record number, as on the patient card. */
            mrn: string;
            password: string;
        };
        PortalFacility: {
            /** Format: uuid */
            id: string;
            name: string;
        };
        /** @description The activation code, shown once to hand over to the patient. */
        PortalInvite: {
            code: string;
            /** Format: date-time */
            expires_at: string;
            mrn: string;
        };
        PortalInvoice: {
            /** Format: date-time */
            created_at: string;
            number: string;
            /** Format: date-time */
            paid_at?: string | null;
            status: components["schemas"]["InvoiceStatus"];
            total: string;
            unit_name: string;
            /** Format: date */
            visit_date: string;
        };
        PortalLabItem: {
            /** @description normal, low, high, critical_low, critical_high or abnormal. */
            flag?: string | null;
            reference?: string | null;
            test_name: string;
            unit?: string | null;
            value?: string | null;
        };
        PortalLabOrder: {
            conclusion?: string | null;
            items: components["schemas"]["PortalLabItem"][];
            number: string;
            /** Format: date-time */
            validated_at: string;
        };
        PortalLoginInput: {
            /** Format: uuid */
            facility_id: string;
            mrn: string;
            password: string;
        };
        PortalProfile: {
            /** Format: date */
            birth_date: string;
            csrf_token: string;
            facility_name: string;
            full_name: string;
            mrn: string;
            phone?: string | null;
            sex: string;
        };
        PortalRadiologyReport: {
            exam_name: string;
            findings: string;
            impression: string;
            modality: string;
            number: string;
            /** Format: date-time */
            reported_at: string;
        };
        PortalSessionInfo: {
            /** @description Sent back in the CSRF header on requests that change data. */
            csrf_token: string;
        };
        /** @enum {string} */
        PortalStatus: "invited" | "active" | "revoked";
        PortalVisit: {
            /** @description ICD-10 code and name, the primary diagnosis first. */
            diagnoses: string[];
            /** Format: uuid */
            id: string;
            payer: components["schemas"]["Payer"];
            practitioner_name?: string | null;
            status: components["schemas"]["VisitStatus"];
            unit_name: string;
            /** Format: date */
            visit_date: string;
        };
        PostingRule: {
            /**
             * Format: uuid
             * @description None: not posted yet.
             */
            account_id?: string | null;
            /** @description `payment.cash`, `line.drug`, ... */
            key: string;
        };
        PostingRulesInput: {
            rules: components["schemas"]["PostingRule"][];
        };
        /**
         * @description Clinical role of an employee who serves patients, if any.
         * @enum {string}
         */
        PractitionerKind: "doctor" | "specialist" | "dentist" | "nurse" | "midwife" | "pharmacist" | "other";
        Prescription: {
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            items: components["schemas"]["PrescriptionItem"][];
            note?: string | null;
            status: components["schemas"]["PrescriptionStatus"];
            /** Format: date-time */
            submitted_at?: string | null;
            /** Format: uuid */
            visit_id: string;
        };
        /** @description The whole draft prescription; items replace the earlier list. */
        PrescriptionInput: {
            items: components["schemas"]["PrescriptionItemInput"][];
            note?: string | null;
        };
        PrescriptionItem: {
            dose: string;
            /** Format: uuid */
            drug_id: string;
            drug_name: string;
            frequency: string;
            /** Format: uuid */
            id: string;
            instructions?: string | null;
            /** @example 30 */
            quantity: string;
            route: components["schemas"]["Route"];
        };
        PrescriptionItemInput: {
            /** @description "500 mg", "1 tablet" */
            dose: string;
            /** Format: uuid */
            drug_id: string;
            /** @description "3 x 1", "1 x 1 pagi" */
            frequency: string;
            instructions?: string | null;
            /** @example 30 */
            quantity: string;
            route: components["schemas"]["Route"];
        };
        PrescriptionReview: {
            note?: string | null;
            /** Format: date-time */
            reviewed_at: string;
            reviewer_name: string;
        };
        /**
         * @description Where a prescription stands between the doctor and the pharmacy.
         * @enum {string}
         */
        PrescriptionStatus: "draft" | "submitted" | "reviewed" | "dispensed" | "cancelled";
        /** @enum {string} */
        Priority: "routine" | "urgent";
        Procedure: {
            code: string;
            code_version: string;
            display: string;
            /** Format: uuid */
            doctor_id?: string | null;
            /** Format: uuid */
            id: string;
            note?: string | null;
            /** Format: uuid */
            nurse_id?: string | null;
            /** Format: int32 */
            quantity: number;
            /** Format: date-time */
            recorded_at: string;
            /** Format: date-time */
            removed_at?: string | null;
            removed_reason?: string | null;
            /** Format: uuid */
            tariff_id?: string | null;
        };
        ProcedureInput: {
            /** @description An ICD-9-CM code of the active version, for example "96.04". */
            code: string;
            /**
             * Format: uuid
             * @description The doctor who did it; whoever records it, when a doctor, or the
             *     doctor of the visit when left out.
             */
            doctor_id?: string | null;
            note?: string | null;
            /**
             * Format: uuid
             * @description The nurse or other staff who did it or assisted; whoever records it,
             *     when not a doctor, when left out.
             */
            nurse_id?: string | null;
            /** Format: int32 */
            quantity?: number;
            /**
             * Format: uuid
             * @description The tariff the cashier charges for it.
             */
            tariff_id?: string | null;
        };
        /**
         * @description The goods a purchase was for.
         * @enum {string}
         */
        PurchaseDomain: "pharmacy" | "general" | "kitchen" | "asset";
        QualityEntry: {
            /** @description The answers, to show the main ones in a list. */
            answers: {
                [key: string]: unknown;
            };
            author_name: string;
            category: components["schemas"]["FormCategory"];
            /** Format: date-time */
            created_at: string;
            form: string;
            /** Format: uuid */
            id: string;
            level?: null | components["schemas"]["FormLevel"];
            mrn?: string | null;
            /** Format: date */
            occurred_on: string;
            outcome?: string | null;
            patient_name?: string | null;
            status: components["schemas"]["QualityStatus"];
            title: string;
            /** Format: uuid */
            unit_id?: string | null;
            unit_name?: string | null;
        };
        QualityInput: {
            answers: {
                [key: string]: unknown;
            };
            /** @description Code of a form with the scope `facility`. */
            form: string;
            /** Format: date */
            occurred_on: string;
            /**
             * Format: uuid
             * @description The patient an incident or an infection is about.
             */
            patient_id?: string | null;
            /** Format: uuid */
            unit_id?: string | null;
        };
        QualityRecord: components["schemas"]["QualityEntry"] & {
            definition: components["schemas"]["FormDefinition"];
            follow_ups: components["schemas"]["FollowUp"][];
            result: components["schemas"]["FormResult"];
            void_reason?: string | null;
            /** @description The viewer may mark it as entered in error. */
            voidable: boolean;
            /** Format: date-time */
            voided_at?: string | null;
            voided_by_name?: string | null;
        };
        /** @enum {string} */
        QualityStatus: "open" | "closed" | "voided";
        /** @description Records of a form counted over time. */
        QualitySummary: {
            /** Format: date */
            from: string;
            /** @description `2026-12-31`, `2026-12` or `2026`, in order, only those with records. */
            periods: string[];
            rows: components["schemas"]["QualitySummaryRow"][];
            /** Format: date */
            to: string;
            total: components["schemas"]["QualityTally"];
        };
        QualitySummaryRow: {
            /** @description One for each period. */
            cells: components["schemas"]["QualityTally"][];
            /** @description Empty for records without a unit, level or answer. */
            label?: string | null;
            total: components["schemas"]["QualityTally"];
        };
        QualityTally: {
            /** @description Rates by measure; left out where there was nothing to count over. */
            rates: {
                [key: string]: number;
            };
            /** Format: int64 */
            records: number;
            /** @description Sums of the numbers, by question. */
            totals: {
                [key: string]: number;
            };
        };
        /** @description A visit in the polyclinic queue, with its current vital signs. */
        QueueEntry: {
            visit: components["schemas"]["Visit"];
            vitals?: null | components["schemas"]["VitalSigns"];
        };
        RadiologyExam: {
            body_part?: string | null;
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            loinc_code?: string | null;
            modality: components["schemas"]["Modality"];
            name: string;
            /** Format: uuid */
            tariff_id?: string | null;
        };
        RadiologyExamInput: {
            body_part?: string | null;
            /** @description Ignored when changing an examination. */
            code: string;
            is_active?: boolean;
            loinc_code?: string | null;
            modality: components["schemas"]["Modality"];
            name: string;
            /** Format: uuid */
            tariff_id?: string | null;
        };
        RadiologyOrder: {
            /** Format: int32 */
            age_years: number;
            /** Format: date */
            birth_date: string;
            body_part?: string | null;
            cancelled_reason?: string | null;
            clinical_note?: string | null;
            /** @description Earlier reports an addendum followed, newest first. */
            earlier_reports: components["schemas"]["RadiologyReport"][];
            exam_name: string;
            /** Format: uuid */
            id: string;
            modality: components["schemas"]["Modality"];
            mrn: string;
            /** @description Also the DICOM accession number. */
            number: string;
            /** Format: date-time */
            ordered_at: string;
            ordered_by_name: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            /** Format: date-time */
            performed_at?: string | null;
            performed_by_name?: string | null;
            performed_note?: string | null;
            priority: components["schemas"]["Priority"];
            report?: null | components["schemas"]["RadiologyReport"];
            sex: components["schemas"]["Sex"];
            status: components["schemas"]["RadiologyStatus"];
            study_instance_uid?: string | null;
            unit_name: string;
            /** @description Opens the study in the facility's PACS viewer, when one is set up. */
            viewer_link?: string | null;
            /** Format: uuid */
            visit_id: string;
        };
        /**
         * @description Examinations ordered for a visit; each becomes its own order with its
         *     own accession number.
         */
        RadiologyOrderInput: {
            clinical_note?: string | null;
            exam_ids: string[];
            priority: components["schemas"]["Priority"];
        };
        RadiologyReport: {
            /** @description Set on an addendum to an earlier report. */
            addendum_reason?: string | null;
            findings: string;
            impression: string;
            /** Format: date-time */
            reported_at: string;
            reporter_name: string;
        };
        RadiologySettings: {
            /** @description PACS viewer URL with `{accession}` and/or `{study_uid}`. */
            viewer_url?: string | null;
        };
        /** @enum {string} */
        RadiologyStatus: "ordered" | "performed" | "reported" | "cancelled";
        RecapRow: {
            /** Format: int64 */
            absent: number;
            /** Format: int64 */
            early_minutes: number;
            employee: components["schemas"]["StaffMember"];
            /** Format: int64 */
            late_count: number;
            /** Format: int64 */
            late_minutes: number;
            /** Format: int64 */
            on_leave: number;
            /** Format: int64 */
            present: number;
            /** Format: int64 */
            rostered: number;
        };
        /** @description Goods received from a supplier into a store. */
        ReceiptInput: {
            /** Format: date */
            invoice_date: string;
            invoice_no: string;
            items: components["schemas"]["ReceiptItemInput"][];
            note?: string | null;
            /** Format: uuid */
            store_id: string;
            /** Format: uuid */
            supplier_id: string;
        };
        ReceiptItemInput: {
            batch_no: string;
            /** Format: uuid */
            drug_id: string;
            /** Format: date */
            expiry_date: string;
            /** @example 100 */
            quantity: string;
            /**
             * @description Purchase price per unit.
             * @example 250.00
             */
            unit_cost: string;
        };
        /** @description Something someone owes the facility. */
        Receivable: {
            /** @example 150000.00 */
            amount: string;
            category?: string | null;
            /** Format: uuid */
            collection_id?: string | null;
            collection_number?: string | null;
            debtor: components["schemas"]["Debtor"];
            /** @description The guarantor, the person, the patient or BPJS Kesehatan. */
            debtor_name: string;
            description: string;
            /** Format: date */
            due_on: string;
            /** Format: uuid */
            guarantor_id?: string | null;
            /** Format: uuid */
            id: string;
            /** Format: uuid */
            invoice_id?: string | null;
            invoice_number?: string | null;
            /** Format: date */
            issued_on: string;
            kind: components["schemas"]["ReceivableKind"];
            mrn?: string | null;
            number: string;
            /** @example 150000.00 */
            outstanding: string;
            /** Format: uuid */
            patient_id?: string | null;
            patient_name?: string | null;
            /**
             * @description Paid or written off so far.
             * @example 150000.00
             */
            settled: string;
            status: components["schemas"]["ReceivableStatus"];
        };
        ReceivableDetail: {
            payments: components["schemas"]["ReceivablePayment"][];
            receivable: components["schemas"]["Receivable"];
        };
        /** @description A service billed outside a visit, or money lent. */
        ReceivableInput: {
            /** @example 150000.00 */
            amount: string;
            category?: string | null;
            description: string;
            /** Format: date */
            due_on?: string | null;
            /**
             * Format: uuid
             * @description Who owes it: a guarantor, or a person by name.
             */
            guarantor_id?: string | null;
            /** Format: date */
            issued_on?: string | null;
            /** @description `service` or `loan`; an invoice makes its own. */
            kind: components["schemas"]["ReceivableKind"];
            method?: null | components["schemas"]["MoneyMethod"];
            person_name?: string | null;
        };
        /** @enum {string} */
        ReceivableKind: "invoice" | "service" | "loan";
        ReceivablePayment: {
            /** @example 150000.00 */
            amount: string;
            /**
             * @description Written off when above zero; paid on top when below.
             * @example 150000.00
             */
            difference: string;
            /** Format: uuid */
            id: string;
            method?: null | components["schemas"]["MoneyMethod"];
            note?: string | null;
            number: string;
            /** Format: date */
            paid_on: string;
            received_by_name: string;
            reference?: string | null;
        };
        /** @description Money received for a receivable, or what is written off. */
        ReceivablePaymentInput: {
            /** @example 150000.00 */
            amount: string;
            /**
             * @description Above zero to write off a part, below when more was paid than owed.
             * @example 150000.00
             */
            difference?: string | null;
            method?: null | components["schemas"]["MoneyMethod"];
            note?: string | null;
            /** Format: date */
            paid_on?: string | null;
            reference?: string | null;
        };
        /** @enum {string} */
        ReceivableStatus: "open" | "settled" | "void";
        Received: {
            /** @example 8415000.00 */
            amount: string;
            /** Format: int64 */
            count: number;
            method: components["schemas"]["PaymentMethod"];
        };
        ReceiveInput: {
            /** @description State of the specimen: too little, no fixative, leaking. */
            note?: string | null;
        };
        /**
         * @description Who took the drugs at the pharmacy counter.
         * @enum {string}
         */
        ReceiverRelation: "patient" | "family" | "other";
        Reconciliation: {
            /** Format: date */
            date: string;
            lines: components["schemas"]["BankStatementLine"][];
            matched: string;
            money_in: string;
            /** @description Bank payments confirmed that day that no statement line matches yet. */
            unmatched_payments: components["schemas"]["BankPayment"][];
        };
        RecoveryCodes: {
            /** @description Shown once. Each code works one time. */
            codes: string[];
        };
        Referral: {
            /** @description `primary_referral` or `hospital_referral`. */
            basis: components["schemas"]["SepBasis"];
            /** Format: date */
            date: string;
            diagnosis_code?: string | null;
            diagnosis_name?: string | null;
            expired: boolean;
            from_code: string;
            from_name: string;
            number: string;
            poli_code?: string | null;
            poli_name?: string | null;
            /**
             * Format: date
             * @description A referral is valid for 90 days.
             */
            valid_until: string;
        };
        RefreshRequest: {
            refresh_token: string;
        };
        /** @description The newest release the registry reported (only with the update check on). */
        ReleaseInfo: {
            /** Format: date-time */
            checked_at: string;
            current_version: string;
            latest_version: string;
            /** @description True when `latest_version` is newer than this installation. */
            newer: boolean;
            release_url?: string | null;
            security: boolean;
        };
        /** @enum {string} */
        Religion: "islam" | "protestant" | "catholic" | "hindu" | "buddhist" | "confucian" | "other";
        /** @description Why an entry is set aside. It stays in the record. */
        RemoveEntry: {
            reason: string;
        };
        /** @description Something that can be counted, such as visits or drugs handed out. */
        ReportDataset: {
            code: string;
            /**
             * @description What to count by, `day`, `month`, `year`, `weekday` and `hour`
             *     included.
             */
            dimensions: components["schemas"]["ReportDimension"][];
            measures: components["schemas"]["ReportMeasure"][];
        };
        ReportDimension: {
            code: string;
            /** @description The values are codes; their names are messages under this key. */
            labels?: string | null;
            /** @description Names patients: opening such a report is logged. */
            personal: boolean;
            /** @description The possible values in order, when they are few. */
            values: string[];
        };
        ReportInput: {
            /** @description Required for an addendum to a released report. */
            addendum_reason?: string | null;
            findings: string;
            impression: string;
        };
        ReportMeasure: {
            code: string;
            /** @description `count`, `quantity`, `money`, `minutes`, `days` or `percent`. */
            unit: string;
        };
        RescheduleInput: {
            /** Format: int32 */
            expected_minutes: number;
            /** Format: date-time */
            scheduled_at: string;
            /** Format: uuid */
            theatre_id: string;
        };
        /**
         * @description How a result compares with its reference.
         * @enum {string}
         */
        ResultFlag: "normal" | "low" | "high" | "critical_low" | "critical_high" | "abnormal";
        ResultInput: {
            /** @description For text results: outside the reference. */
            abnormal?: boolean;
            note?: string | null;
            /** Format: uuid */
            order_item_id: string;
            /** @description A number (`13.2`) for numeric tests, text otherwise. */
            value: string;
        };
        /**
         * @description Values entered for some or all tests of a collected order. After
         *     validation, each changed value needs a correction reason.
         */
        ResultsInput: {
            correction_reason?: string | null;
            items: components["schemas"]["ResultInput"][];
        };
        ReverseInput: {
            /**
             * Format: date
             * @description The date of the reversal; the original's date when left out.
             */
            entry_date?: string | null;
            reason: string;
        };
        /** @description The pharmacist's checks (telaah resep). Each must be confirmed. */
        ReviewInput: {
            /** @description Patient, prescriber, date and signature are complete. */
            administrative: boolean;
            /** @description Dose, duplication, interactions, allergies and contraindications. */
            clinical: boolean;
            note?: string | null;
            /** @description Dosage form, strength, stability and compatibility fit. */
            pharmaceutical: boolean;
        };
        RevokedSessions: {
            /** Format: int32 */
            ended: number;
        };
        Role: {
            /**
             * @description Stable code of a system role (`system_admin`, `facility_admin`,
             *     `staff`); generated for roles made in a facility.
             */
            code: string;
            /** Format: uuid */
            id: string;
            /** @description System roles exist in every facility and cannot be changed. */
            is_system: boolean;
            name: string;
            permissions: string[];
            /**
             * Format: int64
             * @description Users holding this role in the facility.
             */
            user_count: number;
        };
        RoleInput: {
            name: string;
            permissions: string[];
        };
        Room: {
            beds: components["schemas"]["Bed"][];
            care_class: components["schemas"]["CareClass"];
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
            sex: components["schemas"]["RoomSex"];
            /**
             * Format: uuid
             * @description The ward (a unit of kind inpatient).
             */
            unit_id: string;
            unit_name: string;
        };
        RoomInput: {
            /** @description Codes of the beds to create with the room, for example A, B, C. */
            beds?: string[];
            care_class: components["schemas"]["CareClass"];
            code: string;
            name: string;
            sex?: components["schemas"]["RoomSex"];
            /** Format: uuid */
            unit_id: string;
        };
        /** @enum {string} */
        RoomSex: "male" | "female" | "mixed";
        RoomUpdate: {
            care_class: components["schemas"]["CareClass"];
            is_active: boolean;
            name: string;
            sex: components["schemas"]["RoomSex"];
        };
        Roster: {
            entries: components["schemas"]["RosterEntry"][];
            /** Format: date */
            from: string;
            /** @description Approved leave in the period. */
            leave: components["schemas"]["Leave"][];
            shifts: components["schemas"]["Shift"][];
            staff: components["schemas"]["StaffMember"][];
            /** Format: date */
            to: string;
        };
        RosterEntry: {
            /** Format: date */
            day: string;
            /** Format: uuid */
            employee_id: string;
            /**
             * Format: uuid
             * @description Empty takes the employee off the roster for the day.
             */
            shift_id?: string | null;
        };
        RosterInput: {
            entries: components["schemas"]["RosterEntry"][];
        };
        RoundPatient: {
            /** Format: date-time */
            last_note_at?: string | null;
            /** @description True when the user has an unsigned draft note on the visit. */
            my_draft: boolean;
            /**
             * Format: int64
             * @description Current signed CPPT notes of the visit.
             */
            notes_signed: number;
            visit: components["schemas"]["Visit"];
            vitals?: null | components["schemas"]["VitalSigns"];
        };
        Rounds: {
            patients: components["schemas"]["RoundPatient"][];
            practitioner_kind?: string | null;
            /**
             * @description The employee the user is in this facility; null when the account is
             *     not linked to one (an administrator links it under Users).
             */
            practitioner_name?: string | null;
            /** Format: uuid */
            unit_id?: string | null;
        };
        /** @enum {string} */
        Route: "oral" | "topical" | "inhalation" | "ophthalmic" | "otic" | "nasal" | "rectal" | "vaginal" | "injection" | "other";
        /** @enum {string} */
        SatusehatEnvironment: "development" | "staging" | "production";
        SatusehatLocation: {
            location_id?: string | null;
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
        };
        /** @description The facility's SATUSEHAT settings. The client secret is never returned. */
        SatusehatSettings: {
            auth_url: string;
            base_url: string;
            client_id: string;
            configured: boolean;
            enabled: boolean;
            environment?: null | components["schemas"]["SatusehatEnvironment"];
            has_secret: boolean;
            locations: components["schemas"]["SatusehatLocation"][];
            organization_id: string;
            /** Format: date-time */
            updated_at?: string | null;
        };
        /** @description URLs come from the SATUSEHAT documentation of each environment. */
        SatusehatSettingsInput: {
            auth_url: string;
            base_url: string;
            client_id: string;
            /** @description Leave empty to keep the stored secret. */
            client_secret?: string | null;
            enabled: boolean;
            environment: components["schemas"]["SatusehatEnvironment"];
            organization_id: string;
        };
        Schedule: {
            /**
             * Format: int64
             * @description Visits already registered on this schedule for the day asked about
             *     (today by default).
             */
            booked: number;
            /** @description False when the practitioner was deactivated: the schedule is not bookable. */
            employee_active: boolean;
            /** Format: uuid */
            employee_id: string;
            employee_name: string;
            /** @example 12:00 */
            ends_at: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            /**
             * Format: int32
             * @description Patients per session; absent means no limit.
             */
            quota?: number | null;
            /** @example 08:00 */
            starts_at: string;
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
            /**
             * Format: int32
             * @description ISO weekday: 1 is Monday, 7 is Sunday.
             */
            weekday: number;
        };
        ScheduleActive: {
            is_active: boolean;
        };
        /** @description A Malnutrition Screening Tool (MST) result. */
        Screening: {
            /** @description A score of 2 or more: the patient should be seen by a dietitian. */
            at_risk: boolean;
            /** Format: uuid */
            id: string;
            note?: string | null;
            poor_appetite: boolean;
            /** Format: date-time */
            recorded_at: string;
            recorded_by_name: string;
            /** Format: int32 */
            score: number;
            weight_loss: components["schemas"]["WeightLoss"];
        };
        ScreeningInput: {
            note?: string | null;
            poor_appetite: boolean;
            weight_loss: components["schemas"]["WeightLoss"];
        };
        /** @description A security notice for the signed-in user. */
        SecurityNotification: {
            /** Format: date-time */
            created_at: string;
            /** @description `ip` and `user_agent` of the sign-in, where known. */
            details: unknown;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["NotificationKind"];
            /** Format: date-time */
            read_at?: string | null;
        };
        Sep: {
            basis: components["schemas"]["SepBasis"];
            card_number: string;
            class_entitled?: string | null;
            control_number?: string | null;
            /** Format: date-time */
            created_at: string;
            diagnosis_code: string;
            dpjp_code: string;
            /** Format: uuid */
            id: string;
            number: string;
            participant_kind?: string | null;
            participant_name: string;
            poli_code: string;
            referral_number?: string | null;
            /** Format: date */
            sep_date: string;
            service: components["schemas"]["SepService"];
            /** Format: uuid */
            visit_id: string;
        };
        /**
         * @description What a visit's SEP rests on.
         * @enum {string}
         */
        SepBasis: "primary_referral" | "hospital_referral" | "control" | "emergency" | "admission";
        SepDeleteInput: {
            reason: string;
        };
        SepInput: {
            basis: components["schemas"]["SepBasis"];
            card_number: string;
            /** @description Control letter number, for a control visit. */
            control_number?: string | null;
            /** @description ICD-10 code of the initial diagnosis. */
            diagnosis_code: string;
            note?: string | null;
            phone: string;
            /** Format: date */
            referral_date?: string | null;
            referral_number?: string | null;
            /** @description BPJS code of the referring facility. */
            referral_ppk?: string | null;
        };
        /** @enum {string} */
        SepService: "outpatient" | "emergency" | "inpatient";
        ServeInput: {
            /** Format: date */
            day: string;
            meal: components["schemas"]["Meal"];
            status: components["schemas"]["MealStatus"];
        };
        /** @description The doctor responsible for a supporting service, named on its reports. */
        ServiceLead: {
            /** Format: uuid */
            employee_id: string;
            employee_name: string;
            service: components["schemas"]["SupportService"];
        };
        ServiceLeadInput: {
            /**
             * Format: uuid
             * @description A doctor of the facility; none when left out.
             */
            employee_id?: string | null;
        };
        /** @description A queue number of a service unit, as staff see it. */
        ServiceTicket: {
            /** Format: int32 */
            call_count: number;
            /** Format: date-time */
            called_at?: string | null;
            /** @description The counter it was called to, for example "2" (Loket 2). */
            counter?: string | null;
            /** Format: uuid */
            id: string;
            /** Format: date-time */
            issued_at: string;
            mrn?: string | null;
            /** Format: int32 */
            number: number;
            /** @description The visit's patient, when the ticket belongs to a visit. */
            patient_name?: string | null;
            /** @description K-007 for the cashier's seventh number of the day. */
            queue_code: string;
            /** Format: date-time */
            served_at?: string | null;
            /** @description `kiosk` or `staff`. */
            source: string;
            status: components["schemas"]["TicketStatus"];
            /** Format: date */
            ticket_date: string;
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
            /** Format: uuid */
            visit_id?: string | null;
        };
        /** @description One signed-in device of the current user. */
        SessionInfo: {
            /** Format: date-time */
            created_at: string;
            /** @description The session making this request. */
            current: boolean;
            /** Format: uuid */
            id: string;
            ip?: string | null;
            kind: components["schemas"]["ClientKind"];
            /** Format: date-time */
            last_seen_at: string;
            user_agent?: string | null;
        };
        SetupRequest: {
            admin: components["schemas"]["NewAdmin"];
            facility: components["schemas"]["NewFacility"];
            /** @description Printed in the API log on first start, or set in configuration. */
            setup_token: string;
            telemetry: components["schemas"]["TelemetrySettingsInput"];
        };
        SetupStatus: {
            /** @description True until the first administrator exists. */
            needs_setup: boolean;
        };
        /** @enum {string} */
        Sex: "male" | "female" | "unknown";
        Shift: {
            code: string;
            /**
             * @description Ends the next day when it is not after the start.
             * @example 14:00
             */
            ends_at: string;
            /** Format: int32 */
            grace_minutes: number;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
            /** @example 07:00 */
            starts_at: string;
        };
        ShiftInput: {
            code: string;
            /** @example 14:00 */
            ends_at: string;
            /** Format: int32 */
            grace_minutes?: number;
            is_active?: boolean;
            name: string;
            /** @example 07:00 */
            starts_at: string;
        };
        SignNote: {
            /**
             * @description Also finish the examination: the visit leaves the queue and the
             *     prescription goes to the pharmacy. Needs a primary diagnosis.
             */
            finish?: boolean;
        };
        /** @enum {string} */
        Specimen: "whole_blood" | "serum" | "plasma" | "urine" | "stool" | "sputum" | "swab" | "csf" | "other";
        SsoClient: {
            client_id: string;
            /** @description True when the application authenticates with a secret. */
            confidential: boolean;
            /** Format: date-time */
            created_at: string;
            /** @description The hospital's own application: no consent page is shown. */
            first_party: boolean;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
            redirect_uris: string[];
        };
        SsoClientInput: {
            /** @description Lower-case letters, digits and dashes, 3 to 63 characters. */
            client_id: string;
            /**
             * @description A server-side application gets a secret; a native or single-page
             *     one does not and must use PKCE.
             */
            confidential: boolean;
            /**
             * @description False for an application that is not the hospital's own, whose users
             *     are asked before it gets their name.
             */
            first_party?: boolean;
            name: string;
            redirect_uris: string[];
        };
        /** @description A client with its secret, shown only when it is made. */
        SsoClientSecret: {
            client: components["schemas"]["SsoClient"];
            client_secret?: string | null;
        };
        SsoClientUpdate: {
            first_party?: boolean;
            is_active: boolean;
            name: string;
            redirect_uris: string[];
        };
        /** @description The user's answer on the consent page, with the request it answers. */
        SsoConsentDecision: {
            approve: boolean;
            request: components["schemas"]["AuthorizeQuery"];
        };
        /** @description What the consent page shows: which application asks for what. */
        SsoConsentInfo: {
            client_id: string;
            name: string;
            scopes: string[];
        };
        /** @description Where the browser goes after the consent page. */
        SsoConsentResult: {
            redirect: string;
        };
        SsoIdentity: {
            /** @description Verified e-mail address from the provider, if it gave one. */
            email?: string | null;
            issuer: string;
            /** Format: date-time */
            last_used_at?: string | null;
            /** Format: date-time */
            linked_at: string;
        };
        SsoRedirect: {
            /** @description Open this address in the browser to continue at the provider. */
            authorization_url: string;
        };
        SsoStatus: {
            enabled: boolean;
            /** @description Provider name for the sign-in button. */
            label?: string | null;
        };
        StaffMember: {
            employee_number: string;
            full_name: string;
            /** Format: uuid */
            id: string;
            profession: string;
        };
        StatementFetchInput: {
            /** Format: date */
            date: string;
        };
        Statistics: {
            /** Format: int64 */
            cancelled_visits: number;
            /**
             * Format: int64
             * @description Prescriptions handed out by the pharmacy.
             */
            dispenses: number;
            /** @description Emergency visits by disposition (`open` while still there). */
            emergency_disposition: components["schemas"]["Count"][];
            /** @description Emergency visits by triage level (`1` to `5`, `none`). */
            emergency_triage: components["schemas"]["Count"][];
            /** Format: date */
            from: string;
            /** Format: int64 */
            lab_orders: number;
            /**
             * Format: int64
             * @description Of those, patients whose first visit at the facility was in the range.
             */
            new_patients: number;
            /**
             * Format: int64
             * @description Paid invoices and the sum received; only for those who may read
             *     invoices.
             */
            paid_invoices?: number | null;
            /**
             * Format: int64
             * @description Patients with at least one visit in the range.
             */
            patients: number;
            per_day: components["schemas"]["DayCount"][];
            /** @description Per payer code (`self_pay`, `bpjs`). */
            per_payer: components["schemas"]["Count"][];
            /** @description Per unit; `key` is the unit kind, `label` its name. */
            per_unit: components["schemas"]["Count"][];
            /** Format: int64 */
            radiology_orders: number;
            /** @example 1250000.00 */
            receipts?: string | null;
            /** Format: date */
            to: string;
            /** @description The ten most frequent diagnoses; `key` is the ICD-10 code. */
            top_diagnoses: components["schemas"]["Count"][];
            /**
             * Format: int64
             * @description Visits not cancelled.
             */
            visits: number;
        };
        /** @description A stock count (stok opname) of some batches of one store, posted at once. */
        StockCountInput: {
            items: components["schemas"]["CountItemInput"][];
            note?: string | null;
            /** Format: uuid */
            store_id: string;
        };
        /**
         * @description Kinds of numbered pharmacy documents.
         * @enum {string}
         */
        StockDocument: "receipt" | "transfer" | "stock_count";
        StockDocumentDetail: {
            document: components["schemas"]["StockDocumentEntry"];
            lines: components["schemas"]["StockDocumentLine"][];
        };
        /** @description A receipt, transfer or stock count. */
        StockDocumentEntry: {
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /** Format: int64 */
            item_count: number;
            kind: components["schemas"]["StockDocument"];
            note?: string | null;
            number: string;
            /** @description The supplier of a receipt, or the store a transfer went to. */
            other_name?: string | null;
            /** @description The supplier's invoice number of a receipt. */
            reference?: string | null;
            /** @description The receiving store; for a transfer, the store it left. */
            store_name: string;
            user_name: string;
        };
        StockDocumentLine: {
            batch_no: string;
            drug_name: string;
            /** Format: date */
            expiry_date: string;
            /**
             * @description Received, moved or counted.
             * @example 100
             */
            quantity: string;
            reason?: string | null;
            /**
             * @description What the system held when a stock count was posted.
             * @example 40
             */
            system_qty?: string | null;
            unit: string;
            /** @example 250.00 */
            unit_cost?: string | null;
        };
        /** @description Stock of one drug, summed over the chosen stores. */
        StockLine: {
            code: string;
            /** Format: uuid */
            drug_id: string;
            /**
             * @description Stock of expired batches, still on the shelf until counted out.
             * @example 0
             */
            expired: string;
            /** @description At or below the minimum stock. */
            low: boolean;
            /** @example 100 */
            min_stock: string;
            name: string;
            /** Format: date */
            nearest_expiry?: string | null;
            /**
             * @description Usable stock: batches that have not expired.
             * @example 120
             */
            quantity: string;
            strength?: string | null;
            unit: string;
        };
        /** @description Stock of one batch in one store. */
        StockLot: {
            /** Format: uuid */
            batch_id: string;
            batch_no: string;
            expired: boolean;
            /** Format: date */
            expiry_date: string;
            /** @example 40 */
            quantity: string;
            /** Format: uuid */
            store_id: string;
        };
        Store: {
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["StoreKind"];
            name: string;
            /** @description The outpatient pharmacy dispenses from this store. */
            serves_outpatient: boolean;
        };
        StoreInput: {
            /** @description Ignored when changing a store. */
            code: string;
            is_active?: boolean;
            kind: components["schemas"]["StoreKind"];
            name: string;
            /**
             * @description At most one store serves the outpatient pharmacy; setting it here
             *     takes it from the other store.
             */
            serves_outpatient?: boolean;
        };
        /** @enum {string} */
        StoreKind: "warehouse" | "dispensary";
        Study: {
            /** Format: int32 */
            age_years: number;
            cancelled_reason?: string | null;
            clinical_note?: string | null;
            draft?: null | components["schemas"]["StudyReport"];
            /** @description Released reports it replaced, newest first. */
            earlier_reports: components["schemas"]["StudyReport"][];
            exam_name: string;
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["StudyKind"];
            method?: string | null;
            mrn: string;
            number: string;
            /** Format: date-time */
            ordered_at: string;
            ordered_by_name: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            preparation?: string | null;
            priority: components["schemas"]["Priority"];
            /** Format: date-time */
            received_at?: string | null;
            received_by_name?: string | null;
            received_note?: string | null;
            report?: null | components["schemas"]["StudyReport"];
            sex: components["schemas"]["Sex"];
            site?: string | null;
            specimen: string;
            status: components["schemas"]["StudyStatus"];
            unit_name: string;
            /** Format: uuid */
            visit_id: string;
        };
        /** @description An examination of the pathology or microbiology laboratory. */
        StudyExam: {
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["StudyKind"];
            name: string;
            /** Format: uuid */
            tariff_id?: string | null;
        };
        StudyExamInput: {
            code: string;
            is_active?: boolean;
            /** @description Kind and code are ignored when changing an examination. */
            kind: components["schemas"]["StudyKind"];
            name: string;
            /** Format: uuid */
            tariff_id?: string | null;
        };
        /** @description What a report says, by kind of study. */
        StudyFindings: {
            /** @enum {string} */
            kind: "pathology";
            macroscopic: string;
            microscopic: string;
            /** @description Immunohistochemistry and special stains. */
            stains?: string | null;
        } | {
            growth: components["schemas"]["Growth"];
            isolates?: components["schemas"]["Isolate"][];
            /** @enum {string} */
            kind: "microbiology";
            /** @description Gram, Ziehl-Neelsen, KOH and other direct stains. */
            microscopy?: string | null;
        };
        /** @description One specimen to examine. */
        StudyInput: {
            /** @description Clinical information: diagnosis, course, earlier findings. */
            clinical_note?: string | null;
            /** Format: uuid */
            exam_id: string;
            /** @description How it was taken: eksisi, FNAB, aspirasi. */
            method?: string | null;
            /** @description Pathology: the fixative. Microbiology: antibiotics given before. */
            preparation?: string | null;
            priority: components["schemas"]["Priority"];
            /** @description Where it was taken. */
            site?: string | null;
            /** @description Jaringan payudara, darah, pus. */
            specimen: string;
        };
        /** @enum {string} */
        StudyKind: "pathology" | "microbiology";
        StudyReport: {
            /** @description Diagnosis or summary. */
            conclusion?: string | null;
            correction_reason?: string | null;
            findings: components["schemas"]["StudyFindings"];
            /** Format: date-time */
            released_at?: string | null;
            released_by_name?: string | null;
            suggestion?: string | null;
            /** Format: date-time */
            written_at: string;
            written_by_name: string;
        };
        StudyReportInput: {
            conclusion?: string | null;
            /** @description Required when a released report is replaced. */
            correction_reason?: string | null;
            findings: components["schemas"]["StudyFindings"];
            /** @description Releases the report at once; otherwise it is kept as a draft. */
            release?: boolean;
            suggestion?: string | null;
        };
        /** @enum {string} */
        StudyStatus: "ordered" | "received" | "reported" | "cancelled";
        Submission: {
            /** Format: int32 */
            attempts: number;
            /** @description SATUSEHAT's own answer, for the operator. */
            detail?: string | null;
            encounter_id?: string | null;
            mrn: string;
            patient_name: string;
            problem?: null | components["schemas"]["SubmissionProblem"];
            queue_code: string;
            /** Format: date-time */
            queued_at: string;
            /** Format: date-time */
            sent_at?: string | null;
            status: components["schemas"]["SubmissionStatus"];
            unit_name: string;
            /** Format: uuid */
            visit_id: string;
        };
        /**
         * @description Why a visit was not sent; the screen explains each one.
         * @enum {string}
         */
        SubmissionProblem: "not_configured" | "patient_without_nik" | "patient_not_found" | "practitioner_missing" | "practitioner_not_found" | "location_missing" | "unauthorized" | "rejected" | "unreachable";
        /**
         * @description Where a visit stands with SATUSEHAT.
         * @enum {string}
         */
        SubmissionStatus: "queued" | "sent" | "failed" | "skipped";
        Supplier: {
            address?: string | null;
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
            /**
             * Format: int32
             * @description Days to pay an invoice.
             */
            payment_days: number;
            phone?: string | null;
        };
        SupplierInput: {
            address?: string | null;
            /** @description Ignored when changing a supplier. */
            code: string;
            is_active?: boolean;
            name: string;
            /**
             * Format: int32
             * @description Days to pay an invoice; 30 for a new supplier and unchanged for
             *     another when left out.
             */
            payment_days?: number | null;
            phone?: string | null;
        };
        SupplyClose: {
            /** @description Cancels it instead of marking it complete. */
            cancel: boolean;
        };
        SupplyDecision: {
            approve: boolean;
            /** @description Quantities other than asked for; the rest is granted in full. */
            lines?: components["schemas"]["SupplyLineDecision"][];
            /** @description Needed when it is refused. */
            note?: string | null;
        };
        SupplyDocument: components["schemas"]["SupplyDocumentEntry"] & {
            /** Format: date-time */
            created_at: string;
            /** Format: date-time */
            decided_at?: string | null;
            decided_by_name?: string | null;
            decision_note?: string | null;
            lines: components["schemas"]["SupplyLine"][];
            note?: string | null;
            /** Format: uuid */
            source_id?: string | null;
            source_number?: string | null;
            /** Format: uuid */
            supplier_id?: string | null;
            /** Format: uuid */
            unit_id?: string | null;
        };
        SupplyDocumentEntry: {
            created_by_name: string;
            /** Format: date */
            document_date: string;
            domain: components["schemas"]["SupplyDomain"];
            /** Format: uuid */
            id: string;
            kind: components["schemas"]["SupplyDocumentKind"];
            number: string;
            reference_no?: string | null;
            status: components["schemas"]["SupplyStatus"];
            supplier_name?: string | null;
            total: string;
            unit_name?: string | null;
            urgent: boolean;
        };
        SupplyDocumentInput: {
            domain: components["schemas"]["SupplyDomain"];
            kind: components["schemas"]["SupplyDocumentKind"];
            lines: components["schemas"]["SupplyLineInput"][];
            note?: string | null;
            /** @description The invoice of the supplier, or the letter of a grant. */
            reference_no?: string | null;
            /**
             * Format: uuid
             * @description The request, proposal or order this one follows.
             */
            source_id?: string | null;
            /**
             * Format: uuid
             * @description Needed for an order, a receipt and a return to the supplier.
             */
            supplier_id?: string | null;
            /**
             * Format: uuid
             * @description The unit that asks for or gets the goods. Needed for a request and
             *     an issue.
             */
            unit_id?: string | null;
            urgent?: boolean;
        };
        /**
         * @description What a document asks for or did.
         * @enum {string}
         */
        SupplyDocumentKind: "request" | "proposal" | "order" | "receipt" | "grant" | "issue" | "supplier_return" | "disposal" | "count";
        /**
         * @description What the supplies are for.
         * @enum {string}
         */
        SupplyDomain: "general" | "kitchen" | "asset" | "pharmacy";
        SupplyItem: {
            code: string;
            domain: components["schemas"]["SupplyDomain"];
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind?: string | null;
            min_stock: string;
            name: string;
            quantity: string;
            unit: string;
            /** @description Average purchase price of the stock. */
            unit_cost: string;
        };
        /** @description The body to add or change an item. */
        SupplyItemInput: {
            code: string;
            domain: components["schemas"]["SupplyDomain"];
            is_active: boolean;
            /** @description The facility's own grouping. */
            kind?: string | null;
            min_stock: string;
            name: string;
            unit: string;
        };
        SupplyLine: {
            approved?: string | null;
            /** @description In stock before a count. */
            before?: string | null;
            code: string;
            /** @description What later documents took of it. */
            fulfilled: string;
            /** Format: uuid */
            id: string;
            /**
             * Format: uuid
             * @description The item, or the drug when the domain is `pharmacy`.
             */
            item_id: string;
            name: string;
            quantity: string;
            unit: string;
            unit_cost: string;
        };
        SupplyLineDecision: {
            approved: string;
            /** Format: uuid */
            line_id: string;
        };
        SupplyLineInput: {
            /**
             * Format: uuid
             * @description An item, or a drug when the domain is `pharmacy`.
             */
            item_id: string;
            quantity: string;
            /** @description For a proposal, order, receipt or grant. */
            unit_cost?: string | null;
        };
        SupplyMovement: {
            balance_after: string;
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            document_id: string;
            document_kind: components["schemas"]["SupplyDocumentKind"];
            number: string;
            quantity: string;
            supplier_name?: string | null;
            unit_cost: string;
            unit_name?: string | null;
        };
        /**
         * @description Where a document stands.
         * @enum {string}
         */
        SupplyStatus: "submitted" | "approved" | "rejected" | "open" | "done" | "cancelled";
        /**
         * @description Services with a responsible doctor whose name is on their reports.
         * @enum {string}
         */
        SupportService: "laboratory" | "pathology" | "microbiology" | "radiology" | "dialysis" | "blood_bank";
        SurgeryBooking: {
            /** Format: int32 */
            age_years: number;
            anaesthesia: components["schemas"]["Anaesthesia"];
            /** Format: uuid */
            anaesthetist_id?: string | null;
            anaesthetist_name?: string | null;
            /** Format: int32 */
            asa_class?: number | null;
            asa_emergency: boolean;
            /** Format: date */
            birth_date: string;
            cancelled_reason?: string | null;
            /** @description The phases recorded so far, in order. */
            checklist: components["schemas"]["ChecklistEntry"][];
            diagnosis: string;
            /** Format: date-time */
            ended_at?: string | null;
            /** Format: int32 */
            expected_minutes: number;
            /** Format: uuid */
            id: string;
            mrn: string;
            note?: string | null;
            /** @description OK-2026-000001. */
            number: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            planned_procedure: string;
            report?: null | components["schemas"]["OperationReport"];
            /** Format: date-time */
            scheduled_at: string;
            sex: components["schemas"]["Sex"];
            /** Format: date-time */
            started_at?: string | null;
            status: components["schemas"]["BookingStatus"];
            /** Format: uuid */
            surgeon_id: string;
            surgeon_name: string;
            /** Format: uuid */
            tariff_id?: string | null;
            tariff_name?: string | null;
            /** Format: uuid */
            theatre_id: string;
            theatre_name: string;
            /** @description Where the patient comes from: the ward, the emergency room or a clinic. */
            unit_name: string;
            urgency: components["schemas"]["Urgency"];
            /** Format: uuid */
            visit_id: string;
        };
        /** @enum {string} */
        Susceptibility: "susceptible" | "intermediate" | "resistant";
        Tariff: {
            /**
             * @description Rupiah as a decimal string with two places, for example "150000.00".
             * @example 150000.00
             */
            amount: string;
            code: string;
            /** Format: uuid */
            facility_id: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
        };
        /**
         * @description The tariff categories (`tarif_rs`) of E-Klaim.
         * @enum {string}
         */
        TariffCategory: "non_surgical_procedure" | "surgical_procedure" | "consultation" | "specialist" | "nursing" | "support" | "radiology" | "laboratory" | "blood" | "rehabilitation" | "room" | "intensive_care" | "drug" | "chronic_drug" | "chemotherapy_drug" | "medical_device" | "consumable" | "equipment_rental";
        TariffDetail: {
            prices: components["schemas"]["TariffPrice"][];
            /** @description The facility keeps the rest. */
            shares: components["schemas"]["TariffShare"][];
            tariff: components["schemas"]["Tariff"];
        };
        TariffInput: {
            /** @example 150000.00 */
            amount: string;
            is_active?: boolean;
            name: string;
            prices?: components["schemas"]["TariffPrice"][];
            shares?: components["schemas"]["TariffShare"][];
        };
        /** @description The price of a tariff for a payer, a care class or both. */
        TariffPrice: {
            /** @example 150000.00 */
            amount: string;
            care_class?: null | components["schemas"]["CareClass"];
            payer?: null | components["schemas"]["Payer"];
        };
        /** @description What a part gets of a tariff's amount. */
        TariffShare: {
            /** @example 150000.00 */
            amount: string;
            part: components["schemas"]["FeePart"];
        };
        /**
         * @description Exactly what would be sent for the current settings. `None` means that
         *     message is not sent. Shown to admins through "Lihat contoh data".
         */
        TelemetryPreview: {
            basic_stats?: null | components["schemas"]["BasicStatsPayload"];
            facility_registration?: null | components["schemas"]["FacilityRegistrationPayload"];
            kill_switch_active: boolean;
            update_check?: null | components["schemas"]["UpdateCheckPayload"];
        };
        TelemetryPreviewRequest: {
            facility: components["schemas"]["NewFacility"];
            setup_token: string;
            telemetry: components["schemas"]["TelemetrySettingsInput"];
        };
        TelemetrySettingsInput: {
            basic_stats: boolean;
            contact_email?: string | null;
            public_listing: boolean;
            register_facility: boolean;
            update_check: boolean;
        };
        TelemetrySettingsView: {
            basic_stats: boolean;
            contact_email?: string | null;
            /** @description True when `ROSELA_TELEMETRY=off` blocks every transmission. */
            kill_switch_active: boolean;
            public_listing: boolean;
            register_facility: boolean;
            update_check: boolean;
            /** Format: date-time */
            updated_at?: string | null;
        };
        Theatre: {
            code: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            name: string;
        };
        TheatreInput: {
            /** @description Ignored when changing a theatre. */
            code: string;
            is_active?: boolean;
            name: string;
        };
        TicketCall: {
            /** @description The counter calling; left out keeps the one of the last call. */
            counter?: string | null;
        };
        TicketCallNext: {
            /** @description The counter calling, for example "2"; said and shown with the call. */
            counter?: string | null;
            /** Format: uuid */
            unit_id: string;
        };
        /** @enum {string} */
        TicketStatus: "waiting" | "called" | "served" | "skipped";
        /** @description An error of the token endpoint, as OAuth 2.0 defines it. */
        TokenError: {
            error: string;
            error_description: string;
        };
        TokenRequest: {
            client_id?: string | null;
            client_secret?: string | null;
            code?: string | null;
            code_verifier?: string | null;
            grant_type: string;
            redirect_uri?: string | null;
        };
        TokenResponse: {
            access_token: string;
            /** Format: int64 */
            expires_in: number;
            id_token: string;
            scope: string;
            token_type: string;
        };
        TotpConfirmRequest: {
            code: string;
        };
        TotpSetupResponse: {
            otpauth_uri: string;
            secret_base32: string;
        };
        /** @description Batches moved from one store to another. */
        TransferInput: {
            /** Format: uuid */
            from_store_id: string;
            items: components["schemas"]["BatchQuantity"][];
            note?: string | null;
            /** Format: uuid */
            to_store_id: string;
        };
        Triage: {
            /** Format: uuid */
            id: string;
            /** Format: int32 */
            level: number;
            note?: string | null;
            /** Format: date-time */
            triaged_at: string;
            triaged_by_name: string;
        };
        TriageInput: {
            /**
             * Format: int32
             * @description 1 resuscitation, 2 emergency, 3 urgent, 4 semi-urgent, 5 not urgent.
             */
            level: number;
            note?: string | null;
        };
        TrialBalance: {
            credit_total: string;
            debit_total: string;
            rows: components["schemas"]["BalanceRow"][];
            /** Format: date */
            to: string;
        };
        /**
         * @description A patient who cannot be identified yet. Registered on arrival with an
         *     estimated age; the identity is completed later on the patient page.
         */
        UnidentifiedPatient: {
            /**
             * Format: int32
             * @description Estimated age in years.
             */
            estimated_age: number;
            sex: components["schemas"]["Sex"];
        };
        Unit: {
            call_voice: components["schemas"]["CallVoice"];
            code: string;
            /** Format: uuid */
            facility_id: string;
            /** Format: uuid */
            id: string;
            is_active: boolean;
            kind: components["schemas"]["UnitKind"];
            name: string;
            /** @description Prefix of queue numbers (PD gives PD-001). Empty: the letters of the code. */
            queue_prefix?: string | null;
        };
        UnitCallVoice: {
            call_voice: components["schemas"]["CallVoice"];
        };
        /**
         * @description Kind of service unit inside a facility.
         * @enum {string}
         */
        UnitKind: "registration" | "outpatient" | "inpatient" | "emergency" | "pharmacy" | "laboratory" | "radiology" | "cashier" | "administration" | "other";
        /** @description The tariffs a polyclinic charges by itself for every visit. */
        UnitTariff: {
            /** Format: uuid */
            consultation_tariff_id?: string | null;
            /** Format: uuid */
            registration_tariff_id?: string | null;
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
        };
        UnitTariffInput: {
            /**
             * Format: uuid
             * @description Charged once the examination has started.
             */
            consultation_tariff_id?: string | null;
            /** Format: uuid */
            registration_tariff_id?: string | null;
        };
        UnitVisits: {
            /** Format: int64 */
            new_patients: number;
            /** Format: int64 */
            returning: number;
            /** Format: int64 */
            total: number;
            /** Format: uuid */
            unit_id: string;
            /** @description `outpatient` or `emergency`. */
            unit_kind: string;
            unit_name: string;
        };
        UpdateCheckPayload: {
            /** Format: uuid */
            installation_id: string;
            os: string;
            rosela_version: string;
            /** Format: int32 */
            schema_version: number;
        };
        /** @enum {string} */
        Urgency: "elective" | "urgent" | "emergency";
        UserInfo: {
            name?: string | null;
            preferred_username?: string | null;
            sub: string;
        };
        UserUpdate: {
            display_name: string;
            /**
             * Format: uuid
             * @description The employee record this account is in this facility; empty unlinks.
             */
            employee_id?: string | null;
            /** @description The user's roles in this facility. Empty removes the user from it. */
            role_ids: string[];
        };
        ValidateInput: {
            /** @description The validator's interpretation, printed on the report. */
            conclusion?: string | null;
            /** @description What the validator suggests: a repeat, a further test. */
            suggestion?: string | null;
        };
        /** @enum {string} */
        ValueType: "numeric" | "text";
        Visit: {
            /**
             * Format: int32
             * @description Age in whole years on the visit date.
             */
            age_years: number;
            /** Format: int32 */
            call_count: number;
            /** Format: date-time */
            called_at?: string | null;
            cancelled_reason?: string | null;
            /** Format: date-time */
            exam_started_at?: string | null;
            /** Format: date-time */
            finished_at?: string | null;
            /** Format: uuid */
            id: string;
            mrn: string;
            /** Format: uuid */
            patient_id: string;
            patient_name: string;
            payer: components["schemas"]["Payer"];
            /** Format: uuid */
            practitioner_id?: string | null;
            practitioner_name?: string | null;
            /** @description For example PD-015. */
            queue_code: string;
            /** Format: int32 */
            queue_number: number;
            /** Format: date-time */
            registered_at: string;
            /** Format: uuid */
            schedule_id?: string | null;
            sex: components["schemas"]["Sex"];
            source: components["schemas"]["VisitSource"];
            status: components["schemas"]["VisitStatus"];
            /** Format: uuid */
            unit_id: string;
            unit_name: string;
            /** Format: date */
            visit_date: string;
        };
        /** @description The BPJS side of a visit. */
        VisitBpjs: {
            control_letters: components["schemas"]["ControlLetter"][];
            /**
             * @description Control letters of this patient for today or later, to issue a
             *     control visit's SEP from.
             */
            open_control_letters: components["schemas"]["ControlLetter"][];
            sep?: null | components["schemas"]["Sep"];
        };
        VisitCancel: {
            reason: string;
        };
        /** @enum {string} */
        VisitSource: "desk" | "kiosk" | "mobile_jkn" | "import";
        /**
         * @description Where a visit stands in the polyclinic queue.
         * @enum {string}
         */
        VisitStatus: "waiting" | "ready" | "called" | "in_exam" | "finished" | "skipped" | "cancelled";
        VitalSigns: {
            /**
             * Format: double
             * @description Body mass index from weight and height, when both are known.
             */
            bmi?: number | null;
            /** Format: int32 */
            diastolic?: number | null;
            height?: string | null;
            /** Format: uuid */
            id: string;
            /** @description False when a later entry corrected this one. */
            is_current: boolean;
            note?: string | null;
            /** Format: int32 */
            oxygen_saturation?: number | null;
            /** Format: int32 */
            pain_score?: number | null;
            /** Format: int32 */
            pulse?: number | null;
            /** Format: date-time */
            recorded_at: string;
            recorded_by_name: string;
            /** Format: int32 */
            respiratory_rate?: number | null;
            /** Format: int32 */
            systolic?: number | null;
            temperature?: string | null;
            /** Format: uuid */
            visit_id: string;
            weight?: string | null;
        };
        /** @description Vital signs taken at triage. Every field is optional; send what was measured. */
        VitalSignsInput: {
            /**
             * Format: int32
             * @description mmHg
             */
            diastolic?: number | null;
            /**
             * @description Centimetres, one decimal.
             * @example 158
             */
            height?: string | null;
            note?: string | null;
            /**
             * Format: int32
             * @description Percent.
             */
            oxygen_saturation?: number | null;
            /**
             * Format: int32
             * @description 0 to 10.
             */
            pain_score?: number | null;
            /**
             * Format: int32
             * @description Beats per minute.
             */
            pulse?: number | null;
            /**
             * Format: int32
             * @description Breaths per minute.
             */
            respiratory_rate?: number | null;
            /**
             * Format: int32
             * @description mmHg
             */
            systolic?: number | null;
            /**
             * @description Degrees Celsius, one decimal, as a string such as "36.8".
             * @example 36.8
             */
            temperature?: string | null;
            /**
             * @description Kilograms, one decimal.
             * @example 62.5
             */
            weight?: string | null;
        };
        VoidInvoice: {
            reason: string;
        };
        /** @description The census of a ward, or of the hospital when `unit_id` is empty. */
        WardCensus: {
            /** Format: int64 */
            admitted: number;
            /**
             * Format: double
             * @description Average length of stay, days.
             */
            alos?: number | null;
            /** Format: int64 */
            beds: number;
            /**
             * Format: double
             * @description Bed occupancy rate, percent.
             */
            bor?: number | null;
            /**
             * Format: double
             * @description Bed turn over, times in the period.
             */
            bto?: number | null;
            /** Format: int64 */
            died_after_48h: number;
            /** Format: int64 */
            died_before_48h: number;
            /** Format: int64 */
            discharged_alive: number;
            /**
             * Format: double
             * @description Gross death rate, per 1000 discharges.
             */
            gdr?: number | null;
            /** Format: int64 */
            length_of_stay_days: number;
            /**
             * Format: double
             * @description Net death rate, per 1000 discharges.
             */
            ndr?: number | null;
            /** Format: int64 */
            patient_days: number;
            /** Format: int64 */
            patients_at_end: number;
            /** Format: int64 */
            patients_at_start: number;
            /**
             * Format: double
             * @description Turn over interval, days.
             */
            toi?: number | null;
            /** Format: int64 */
            transferred_in: number;
            /** Format: int64 */
            transferred_out: number;
            /** Format: uuid */
            unit_id?: string | null;
            unit_name: string;
        };
        /**
         * @description MST question 1: has the patient lost weight recently without trying,
         *     and how much.
         * @enum {string}
         */
        WeightLoss: "no" | "unsure" | "kg_1_5" | "kg_6_10" | "kg_11_15" | "kg_over_15" | "amount_unsure";
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    login: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LoginRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    logout: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    getMe: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Me"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    pendingMfaMethods: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MfaMethods"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    finishPasskeySignIn: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasskeyLoginRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    startPasskeySignIn: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PasskeyOptions"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    confirmTotp: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TotpConfirmRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RecoveryCodes"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    startTotpSetup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TotpSetupResponse"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    verifyMfa: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MfaVerifyRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listNotifications: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SecurityNotification"];
                };
            };
        };
    };
    markNotificationRead: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                notification_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    markAllNotificationsRead: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    ssoStatus: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoStatus"];
                };
            };
        };
    };
    ssoCallback: {
        parameters: {
            query?: {
                code?: string;
                /** @description Set by the provider when the user cancelled or it refused. */
                error?: string;
                state?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Redirect to the web app */
            303: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    listSsoIdentities: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SsoIdentity"];
                };
            };
        };
    };
    unlinkSsoIdentities: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    ssoLink: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoRedirect"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    ssoStart: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Redirect to the provider */
            303: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPasskeys: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PasskeyInfo"];
                };
            };
        };
    };
    deletePasskey: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                passkey_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    finishPasskeyRegistration: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasskeyRegisterRequest"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PasskeyAdded"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    startPasskeyRegistration: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PasskeyOptions"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    changePassword: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordChange"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    refreshToken: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RefreshRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LoginResponse"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SessionInfo"];
                };
            };
        };
    };
    revokeSession: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                session_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    revokeOtherSessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RevokedSessions"];
                };
            };
        };
    };
    listClinicalForms: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FormSummary"];
                };
            };
        };
    };
    getClinicalForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                code: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormDefinition"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    displayBeds: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_BedAvailability"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    displayBoard: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_BoardUnit"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    displayEvents: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Event stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": unknown;
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    kioskIdentify: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["KioskIdentify"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["KioskPatient"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    kioskMenu: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["KioskMenu"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    kioskServiceTicket: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["KioskTicketRequest"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["KioskServiceTicket"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    kioskServices: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_KioskService"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    kioskRegister: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["KioskVisitRequest"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["KioskTicket"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    deviceSelf: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DeviceSelf"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    pairDevice: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PairRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DevicePaired"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    stream: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Event stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": unknown;
                };
            };
            /** @description Not signed in */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listFacilities: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Facility"];
                };
            };
        };
    };
    createFacility: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewFacility"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Facility"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAssetWork: {
        parameters: {
            query?: {
                kind?: components["schemas"]["AssetWorkKind"];
                status?: components["schemas"]["AssetWorkStatus"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_AssetWork"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    requestAssetWork: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetWorkInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetWork"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateAssetWork: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                work_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetWorkUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetWork"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAssets: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Asset"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createAsset: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getAsset: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                asset_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateAsset: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                asset_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    moveAsset: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                asset_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AssetMovementInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AssetDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAuditEvents: {
        parameters: {
            query?: {
                /** @description Return events older than this sequence number (cursor). */
                before?: number;
                limit?: number;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_AuditEvent"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listBankPayments: {
        parameters: {
            query?: {
                /** @description Day (`YYYY-MM-DD`) the requests were made. */
                date?: string;
                invoice_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_BankPayment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getBankPayment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payment_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BankPayment"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelBankPayment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payment_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BankPayment"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    checkBankPayment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payment_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BankPayment"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            502: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cashierDay: {
        parameters: {
            query?: {
                /** @description Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashierDay"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    billingEvents: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Event stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": unknown;
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listUnitTariffs: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_UnitTariff"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setUnitTariff: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                unit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UnitTariffInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnitTariff"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getAntreanSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AntreanSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveAntreanSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AntreanSettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AntreanSettings"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getAplicaresSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AplicaresSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveAplicaresSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AplicaresSettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AplicaresSettings"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAplicaresRooms: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_AplicaresRoom"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    sendAplicaresRooms: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_AplicaresRoom"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setBpjsDoctorCode: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                employee_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BpjsCodeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BpjsMappings"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getBpjsMappings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BpjsMappings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getBpjsParticipant: {
        parameters: {
            query?: {
                /** @description BPJS card number, 13 digits. */
                card?: string;
                nik?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Participant"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listBpjsReferrals: {
        parameters: {
            query: {
                card: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Referral"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getBpjsSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BpjsSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveBpjsSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BpjsSettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BpjsSettings"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setBpjsPoliCode: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                unit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BpjsCodeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BpjsMappings"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listCashCategories: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_CashCategory"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createCashCategory: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CashCategoryInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashCategory"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateCashCategory: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                category_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CashCategoryInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashCategory"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listCashEntries: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_CashEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createCashEntry: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CashEntryInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    voidCashEntry: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                entry_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CashEntryVoid"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listCashierShifts: {
        parameters: {
            query?: {
                from?: string;
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_CashierShift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    closeCashierShift: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CloseShiftInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashierShift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getCurrentCashierShift: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CurrentCashierShift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    openCashierShift: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["OpenShiftInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CurrentCashierShift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    claimOverview: {
        parameters: {
            query?: {
                /**
                 * @description First discharge day (`YYYY-MM-DD`); the first of this month by
                 *     default.
                 */
                from?: string;
                status?: components["schemas"]["ClaimStatus"];
                /** @description Last discharge day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ClaimOverview"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    prepareClaim: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ClaimPrepareInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Claim"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getClaim: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                claim_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Claim"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    finaliseClaim: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                claim_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Claim"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    groupClaim: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                claim_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Claim"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    reopenClaim: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                claim_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Claim"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    sendClaim: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                claim_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Claim"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getEklaimSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EklaimSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveEklaimSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EklaimSettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EklaimSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listCollections: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Collection"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createCollection: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CollectionInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CollectionDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getCollection: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                collection_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CollectionDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    decideCollection: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                collection_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CollectionDecision"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CollectionDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    payCollection: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                collection_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CollectionPaymentInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CollectionDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listCostRequests: {
        parameters: {
            query?: {
                status?: components["schemas"]["CostRequestStatus"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_CostRequest"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createCostRequest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CostRequestInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CostRequestDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getCostRequest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                request_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CostRequestDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelCostRequest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                request_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CostRequestDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    decideCostRequest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                request_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CostRequestDecision"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CostRequestDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    payCostRequest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                request_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CostRequestPayment"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CostRequestDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listCreditors: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Creditor"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createCreditor: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreditorInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Creditor"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateCreditor: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                creditor_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreditorInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Creditor"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listDepositBalances: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_DepositBalance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listDeposits: {
        parameters: {
            query?: {
                from?: string;
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Deposit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listDevices: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Device"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createDevice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewDevice"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DevicePairing"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    revokeDevice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                device_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    renewDevicePairing: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                device_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DevicePairing"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    placeDevice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                device_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DevicePlacement"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Device"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listDrugs: {
        parameters: {
            query?: {
                /** @description Include drugs that are no longer used. */
                all?: boolean;
                q?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Drug"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createDrug: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DrugInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Drug"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateDrug: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                drug_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DrugInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Drug"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    registerEmergencyArrival: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ArrivalInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EmergencyVisit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    emergencyBoard: {
        parameters: {
            query?: {
                /** @description Also patients who left in the last 24 hours. */
                recent?: boolean;
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_EmergencyVisit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getEmergencyVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EmergencyVisit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    recordEmergencyDisposition: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DispositionInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EmergencyVisit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    recordEmergencyTriage: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TriageInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EmergencyVisit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listEmployees: {
        parameters: {
            query?: {
                /** @description Only employees who serve patients (doctors, nurses, pharmacists). */
                practitioners?: boolean;
                /** @description Name fragment or exact employee number. */
                q?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Employee"];
                };
            };
        };
    };
    createEmployee: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewEmployee"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Employee"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateEmployee: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                employee_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EmployeeUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Employee"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listFeePayments: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FeePayment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    payFees: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FeePaymentInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FeePaymentDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getFeePayment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payment_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FeePaymentDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    voidFeePayment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payment_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FeePaymentVoid"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FeePayment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listFees: {
        parameters: {
            query?: {
                employee_id?: string;
                /** @description The first of the month when left out. */
                from?: string;
                /** @description Only shares that name nobody. */
                nameless?: boolean;
                part?: components["schemas"]["FeePart"];
                /** @description Today when left out. */
                to?: string;
                unpaid?: boolean;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Fee"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    assignFee: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                fee_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FeeAssignInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Fee"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    feesEarned: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FeeEarned"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listFhirClients: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FhirClient"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createFhirClient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FhirClientInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FhirClientSecret"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateFhirClient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                client_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FhirClientUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FhirClient"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    rotateFhirSecret: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                client_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FhirClientSecret"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAccounts: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Account"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createAccount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AccountInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Account"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateAccount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                account_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AccountInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Account"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    useBasicChart: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Account"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    financeCatchUp: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FinanceStatus"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    closeBooks: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CloseInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FinanceStatus"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listJournals: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Journal"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createJournal: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["JournalInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Journal"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getJournal: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                journal_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Journal"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    reverseJournal: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                journal_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReverseInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Journal"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPostingRules: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PostingRule"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    savePostingRules: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PostingRulesInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PostingRule"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    balanceSheet: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BalanceSheet"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cashFlow: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CashFlow"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    incomeStatement: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["IncomeStatement"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    accountLedger: {
        parameters: {
            query: {
                account_id: string;
                from?: string;
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Ledger"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    trialBalance: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TrialBalance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    financeStatus: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FinanceStatus"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getFormRegister: {
        parameters: {
            query: {
                category: components["schemas"]["FormCategory"];
                /** @description Only this form. */
                form?: string;
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                level?: components["schemas"]["FormLevel"];
                /** @description Last day; today by default. At most 366 days after `from`. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormRegister"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                form_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                form_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    correctForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                form_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormCorrection"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    voidForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                form_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormVoid"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listGuarantors: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Guarantor"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createGuarantor: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["GuarantorInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Guarantor"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateGuarantor: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                guarantor_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["GuarantorInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Guarantor"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAttendance: {
        parameters: {
            query?: {
                employee_id?: string;
                /** @description First day (`YYYY-MM-DD`); today by default. */
                from?: string;
                /** @description Last day; six days after `from` by default, at most 62 days after it. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Attendance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    correctAttendance: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                attendance_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AttendanceCorrection"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Attendance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listLeave: {
        parameters: {
            query?: {
                employee_id?: string;
                status?: components["schemas"]["LeaveStatus"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Leave"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    decideLeave: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                leave_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LeaveDecision"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Leave"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    myAttendance: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MyAttendance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    clockIn: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ClockInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Attendance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    clockOut: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Attendance"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    requestLeave: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LeaveInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Leave"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelLeave: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                leave_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Leave"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    attendanceRecap: {
        parameters: {
            query?: {
                /** @description The month, `YYYY-MM`; this month by default. */
                month?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AttendanceRecap"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getRoster: {
        parameters: {
            query?: {
                employee_id?: string;
                /** @description First day (`YYYY-MM-DD`); today by default. */
                from?: string;
                /** @description Last day; six days after `from` by default, at most 62 days after it. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Roster"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setRoster: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RosterInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Roster"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getHrSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HrSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveHrSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["HrSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HrSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listShifts: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Shift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createShift: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ShiftInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Shift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateShift: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                shift_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ShiftInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Shift"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setFacilityIdentity: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FacilityIdentity"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Facility"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAdmissions: {
        parameters: {
            query?: {
                /** @description Also patients discharged in the last 7 days. */
                recent?: boolean;
                /** @description Only this ward. */
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Admission"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    admitPatient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdmissionInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Admission"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getAdmission: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Admission"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setAttendingDoctor: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AttendingInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Admission"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    dischargePatient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DischargeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Admission"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    transferPatient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BedTransferInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Admission"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    bedAvailability: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_BedAvailability"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateBed: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                bed_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BedUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Room"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    bedBoard: {
        parameters: {
            query?: {
                /** @description Also patients discharged in the last 7 days. */
                recent?: boolean;
                /** @description Only this ward. */
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_BoardBed"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listClassTariffs: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ClassTariff"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setClassTariff: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                care_class: components["schemas"]["CareClass"];
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ClassTariffInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ClassTariff"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    pendingAdmissions: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PendingAdmission"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listRooms: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Room"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createRoom: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RoomInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Room"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateRoom: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                room_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RoomUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Room"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    addBed: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                room_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BedInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Room"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listInvoiceLodgings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_InvoiceLodging"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createInvoiceLodging: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["InvoiceLodgingInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvoiceLodgingDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getInvoiceLodging: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                lodging_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvoiceLodgingDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    decideInvoiceLodging: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                lodging_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["InvoiceLodgingDecision"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvoiceLodgingDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getInvoiceSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvoiceSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveInvoiceSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["InvoiceSettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InvoiceSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getInvoice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                invoice_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Invoice"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    issueBankPayment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                invoice_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BankPaymentInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BankPayment"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            502: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    payInvoice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                invoice_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PaymentInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Invoice"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    voidInvoice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                invoice_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VoidInvoice"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Invoice"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getAntibiogram: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Only this specimen, as written on the orders. */
                specimen?: string;
                /** @description Last day; today by default. At most 366 days after `from`. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Antibiogram"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getMicrobiologyTerms: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MicrobiologyTerms"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listLabOrders: {
        parameters: {
            query?: {
                /** @description Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
                status?: components["schemas"]["LabOrderStatus"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_LabOrderEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getLabOrder: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelLabOrder: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CancelOrderInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    collectLabSpecimen: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    enterLabResults: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ResultsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    validateLabOrder: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ValidateInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listLabPanels: {
        parameters: {
            query?: {
                /** @description Include tests that are no longer offered. */
                all?: boolean;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_LabPanel"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createLabPanel: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LabPanelInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabPanel"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateLabPanel: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                panel_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LabPanelInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabPanel"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listStudies: {
        parameters: {
            query?: {
                /**
                 * @description Without dates, every study not yet reported, however old. With
                 *     dates, the studies ordered in the period, in any state.
                 */
                from?: string;
                kind?: components["schemas"]["StudyKind"];
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Study"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getStudy: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                study_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Study"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelStudy: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                study_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CancelOrderInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Study"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    receiveSpecimen: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                study_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReceiveInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Study"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    reportStudy: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                study_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StudyReportInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Study"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listStudyExams: {
        parameters: {
            query?: {
                /** @description Include examinations that are no longer offered. */
                all?: boolean;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_StudyExam"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createStudyExam: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StudyExamInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StudyExam"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateStudyExam: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                exam_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StudyExamInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StudyExam"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listLabTests: {
        parameters: {
            query?: {
                /** @description Include tests that are no longer offered. */
                all?: boolean;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_LabTest"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createLabTest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LabTestInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabTest"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateLabTest: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                test_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LabTestInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabTest"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    correctNote: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                note_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NoteCorrection"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Note"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listDiets: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Diet"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createDiet: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DietInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Diet"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateDiet: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                diet_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DietInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Diet"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    mealList: {
        parameters: {
            query: {
                /** @description Day (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
                meal: components["schemas"]["Meal"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_MealListEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    searchPatients: {
        parameters: {
            query: {
                /** @description Narrows a name search to one birth date (`YYYY-MM-DD`). */
                birth_date?: string;
                /** @description Medical record number, NIK or at least three letters of the name. */
                q: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PatientSummary"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createPatient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PatientInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Patient"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getPatient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Patient"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updatePatient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PatientInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Patient"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAllergies: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Allergy"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    addAllergy: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AllergyInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Allergy"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    removeAllergy: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                allergy_id: string;
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoveEntry"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getPatientDeposit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PatientDeposit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    recordDeposit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DepositInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PatientDeposit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPatientForms: {
        parameters: {
            query?: {
                /** @description Only this form. */
                form?: string;
            };
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FormEntry"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getPortalAccess: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PortalAccess"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    invitePortal: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PortalInvite"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    revokePortal: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PortalAccess"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPatientVisits: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                patient_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Visit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPayablePayments: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day (`YYYY-MM-DD`); today by default. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PayablePayment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    payPayables: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PayablePaymentInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PayablePayment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPayables: {
        parameters: {
            query?: {
                creditor_id?: string;
                domain?: components["schemas"]["PurchaseDomain"];
                /** @description First day of issue. */
                from?: string;
                kind?: components["schemas"]["PayableKind"];
                status?: components["schemas"]["PayableStatus"];
                supplier_id?: string;
                /** @description Last day of issue. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Payable"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createPayable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PayableInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PayableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getPayable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payable_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PayableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    changePayable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payable_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PayableChangeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PayableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    voidPayable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                payable_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PayableVoid"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PayableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getPaymentGateway: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PaymentGatewaySettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    savePaymentGateway: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PaymentGatewayInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PaymentGatewaySettings"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getReconciliation: {
        parameters: {
            query?: {
                /** @description Day (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Reconciliation"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    fetchBankStatement: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StatementFetchInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Reconciliation"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            502: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    matchStatementLine: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                line_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["MatchInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Reconciliation"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    pharmacyEvents: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Event stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": unknown;
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPharmacyPrescriptions: {
        parameters: {
            query?: {
                /** @description Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
                status?: components["schemas"]["PrescriptionStatus"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PharmacyEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getPharmacyPrescription: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                prescription_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PharmacyPrescription"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    dispensePrescription: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                prescription_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DispenseInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PharmacyPrescription"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    reviewPrescription: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                prescription_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReviewInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PharmacyPrescription"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    receiveStock: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReceiptInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StockDocumentDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listStock: {
        parameters: {
            query?: {
                /** @description Only drugs at or below their minimum stock. */
                low?: boolean;
                q?: string;
                /** @description One store; all stores when left out. */
                store_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_StockLine"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    postStockCount: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StockCountInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StockDocumentDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listStockDocuments: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_StockDocumentEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getStockDocument: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                document_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StockDocumentDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    stockLedger: {
        parameters: {
            query: {
                store_id: string;
            };
            header?: never;
            path: {
                drug_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_LedgerLine"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listStockLots: {
        parameters: {
            query?: {
                store_id?: string;
            };
            header?: never;
            path: {
                drug_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_StockLot"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listStores: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Store"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createStore: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StoreInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Store"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateStore: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                store_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StoreInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Store"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSuppliers: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Supplier"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createSupplier: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplierInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Supplier"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateSupplier: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                supplier_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplierInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Supplier"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    transferStock: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TransferInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StockDocumentDetail"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPhrases: {
        parameters: {
            query: {
                /** @description Include phrases that are no longer used. */
                all?: boolean;
                list: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Phrase"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createPhrase: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PhraseInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Phrase"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updatePhrase: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                phrase_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PhraseInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Phrase"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    evaluateQualityForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                code: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormAnswers"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormCheck"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listQualityRecords: {
        parameters: {
            query?: {
                category?: components["schemas"]["FormCategory"];
                form?: string;
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                level?: components["schemas"]["FormLevel"];
                /** @description Last day; today by default. At most 366 days after `from`. */
                to?: string;
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_QualityEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createQualityRecord: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["QualityInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["QualityRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getQualityRecord: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                record_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["QualityRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    followUpQualityRecord: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                record_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FollowUpInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["QualityRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    voidQualityRecord: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                record_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormVoid"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["QualityRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getQualitySummary: {
        parameters: {
            query: {
                /**
                 * @description One row for each `unit`, `level`, or answer to this question; one
                 *     row in all when left out.
                 */
                by?: string;
                form: string;
                /** @description First day; the first of this month by default. */
                from?: string;
                /** @description One column for each day, month or year. */
                period: "day" | "month" | "year";
                /** @description Last day; today by default. At most five years after `from`. */
                to?: string;
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["QualitySummary"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listQueue: {
        parameters: {
            query: {
                practitioner_id?: string;
                unit_id: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_QueueEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    callNext: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CallNext"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    queueEvents: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Event stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "text/event-stream": unknown;
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listRadiologyExams: {
        parameters: {
            query?: {
                all?: boolean;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_RadiologyExam"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createRadiologyExam: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RadiologyExamInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologyExam"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateRadiologyExam: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                exam_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RadiologyExamInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologyExam"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listRadiologyOrders: {
        parameters: {
            query?: {
                /** @description Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
                modality?: components["schemas"]["Modality"];
                status?: components["schemas"]["RadiologyStatus"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_RadiologyOrder"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getRadiologyOrder: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologyOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelRadiologyOrder: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CancelOrderInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologyOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    performRadiology: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PerformInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologyOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    reportRadiology: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                order_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReportInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologyOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getRadiologySettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologySettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveRadiologySettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RadiologySettings"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RadiologySettings"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listReceivables: {
        parameters: {
            query?: {
                debtor?: "patient" | "guarantor" | "bpjs" | "person";
                /** @description Days of issue. */
                from?: string;
                guarantor_id?: string;
                kind?: "invoice" | "service" | "loan";
                patient_id?: string;
                status?: "open" | "settled" | "void";
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Receivable"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createReceivable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReceivableInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ReceivableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getReceivable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                receivable_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ReceivableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    payReceivable: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                receivable_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReceivablePaymentInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ReceivableDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listReportDatasets: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ReportDataset"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    inpatientReport: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day; today by default. At most 366 days after `from`. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["InpatientReport"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    morbidityReport: {
        parameters: {
            query: {
                care: components["schemas"]["MorbidityCare"];
                from?: string;
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MorbidityReport"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    outpatientReport: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); the first of this month by default. */
                from?: string;
                /** @description Last day; today by default. At most 366 days after `from`. */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OutpatientReport"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    pivotReport: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PivotQuery"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PivotReport"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listRoles: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Role"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createRole: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RoleInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Role"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateRole: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                role_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RoleInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Role"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    deleteRole: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                role_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listRounds: {
        parameters: {
            query?: {
                /**
                 * @description Every open visit of this unit (a nurse's view). Without it, the
                 *     visits whose practitioner is the signed-in user's employee record.
                 */
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Rounds"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    checkSatusehat: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ConnectionCheck"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setSatusehatLocation: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                unit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LocationInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SatusehatLocation"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getSatusehatSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SatusehatSettings"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveSatusehatSettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SatusehatSettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SatusehatSettings"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSatusehatSubmissions: {
        parameters: {
            query?: {
                /** @description Day of the visits (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Submission"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    resendSatusehat: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSchedules: {
        parameters: {
            query?: {
                /** @description Only schedules of today's weekday, counting today's visits. */
                today?: boolean;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Schedule"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createSchedule: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewSchedule"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Schedule"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setScheduleActive: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                schedule_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ScheduleActive"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listServiceLeads: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ServiceLead"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setServiceLead: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                service: components["schemas"]["SupportService"];
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ServiceLeadInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ServiceLead"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listServiceTickets: {
        parameters: {
            query: {
                unit_id: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ServiceTicket"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createServiceTicket: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewServiceTicket"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceTicket"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    callServiceTicket: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                ticket_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TicketCall"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceTicket"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    serveServiceTicket: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                ticket_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceTicket"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    skipServiceTicket: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                ticket_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceTicket"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    callNextServiceTicket: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TicketCallNext"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ServiceTicket"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getStatistics: {
        parameters: {
            query?: {
                /** @description First day (`YYYY-MM-DD`); 29 days before `to` by default. */
                from?: string;
                /**
                 * @description Last day; today in the facility's time zone by default. At most 366
                 *     days after `from`.
                 */
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Statistics"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSupplyDocuments: {
        parameters: {
            query?: {
                domain?: components["schemas"]["SupplyDomain"];
                /** @description First day (`YYYY-MM-DD`); all days when left out. */
                from?: string;
                kind?: components["schemas"]["SupplyDocumentKind"];
                status?: components["schemas"]["SupplyStatus"];
                to?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SupplyDocumentEntry"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createSupplyDocument: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplyDocumentInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupplyDocument"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getSupplyDocument: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                document_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupplyDocument"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    closeSupplyDocument: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                document_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplyClose"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupplyDocument"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    decideSupplyDocument: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                document_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplyDecision"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupplyDocument"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSupplyItems: {
        parameters: {
            query: {
                domain: components["schemas"]["SupplyDomain"];
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SupplyItem"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createSupplyItem: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplyItemInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupplyItem"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateSupplyItem: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                item_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SupplyItemInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SupplyItem"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSupplyMovements: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                item_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SupplyMovement"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSurgeryBookings: {
        parameters: {
            query?: {
                /** @description Day of the schedule (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
                /** @description Every operation of one visit instead of a day. */
                visit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SurgeryBooking"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    bookSurgery: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["BookingInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getSurgeryBooking: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelSurgery: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CancelBookingInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    recordSurgeryChecklist: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ChecklistInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    completeSurgery: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    writeOperationReport: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["OperationReportInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    rescheduleSurgery: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RescheduleInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    startSurgery: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                booking_id: string;
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SurgeryBooking"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listTheatres: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Theatre"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createTheatre: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TheatreInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Theatre"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateTheatre: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                theatre_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TheatreInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Theatre"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listTariffs: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Tariff"];
                };
            };
        };
    };
    createTariff: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewTariff"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Tariff"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getTariff: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                tariff_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TariffDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateTariff: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                tariff_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TariffInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TariffDetail"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getTelemetrySettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TelemetrySettingsView"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateTelemetrySettings: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TelemetrySettingsInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TelemetrySettingsView"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    previewTelemetry: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TelemetryPreview"];
                };
            };
        };
    };
    setFacilityTimeZone: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FacilityTimeZoneInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Facility"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listUnits: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Unit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createUnit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewUnit"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Unit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    setUnitCallVoice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                unit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UnitCallVoice"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Unit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listUsers: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FacilityUser"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createUser: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewUser"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FacilityUser"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateUser: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UserUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FacilityUser"];
                };
            };
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    activateUser: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FacilityUser"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    deactivateUser: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                user_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FacilityUser"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    resetUserPassword: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                user_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PasswordReset"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listVisits: {
        parameters: {
            query?: {
                /** @description Day to list (`YYYY-MM-DD`); today in the facility's time zone by default. */
                date?: string;
                practitioner_id?: string;
                unit_id?: string;
            };
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Visit"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NewVisit"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listAdjustments: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Adjustment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    addAdjustment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["AdjustmentInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Adjustment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    removeAdjustment: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                adjustment_id: string;
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Adjustment"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getVisitBpjs: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VisitBpjs"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    callVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    cancelVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VisitCancel"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createControlLetter: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ControlLetterInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ControlLetter"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    addDiagnosis: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DiagnosisInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Diagnosis"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    removeDiagnosis: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                diagnosis_id: string;
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoveEntry"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    finishVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listVisitForms: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_FormEntry"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    evaluateForm: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                code: string;
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["FormAnswers"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormCheck"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getFormSeries: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                code: string;
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FormSeries"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    prepareInvoice: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Invoice"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listVisitLabOrders: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_LabOrder"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    orderLabTests: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LabOrderInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["LabOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listVisitStudies: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Study"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    orderStudy: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StudyInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Study"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    saveNoteDraft: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["NoteInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Note"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    signNote: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SignNote"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getNutritionRecord: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NutritionRecord"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    writeNutritionCareNote: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CareNoteInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NutritionRecord"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    orderDiet: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DietOrderInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NutritionRecord"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    recordMealIntake: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["IntakeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NutritionRecord"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    serveMeal: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ServeInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NutritionRecord"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    screenNutrition: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ScreeningInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["NutritionRecord"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    savePrescription: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PrescriptionInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Prescription"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    submitPrescription: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Prescription"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    addProcedure: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ProcedureInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Procedure"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    removeProcedure: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                procedure_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RemoveEntry"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listVisitRadiologyOrders: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_RadiologyOrder"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    orderRadiology: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RadiologyOrderInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_RadiologyOrder"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getClinicalRecord: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ClinicalRecord"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createSep: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SepInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Sep"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    deleteSep: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SepDeleteInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VisitBpjs"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    skipVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    startVisit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Visit"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listVitals: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_VitalSigns"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    recordVitals: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
                visit_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VitalSignsInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VitalSigns"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getHealth: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Health"];
                };
            };
        };
    };
    snapNotify: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                facility_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": Record<string, never>;
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listPermissions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Permission"];
                };
            };
        };
    };
    portalActivate: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PortalActivateInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PortalSessionInfo"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    portalFacilities: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PortalFacility"];
                };
            };
        };
    };
    portalInvoices: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PortalInvoice"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    portalLabResults: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PortalLabOrder"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    portalLogin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PortalLoginInput"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PortalSessionInfo"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    portalLogout: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    portalMe: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PortalProfile"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    portalRadiologyReports: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PortalRadiologyReport"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    portalVisits: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_PortalVisit"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    runSetup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SetupRequest"];
            };
        };
        responses: {
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getSetupStatus: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SetupStatus"];
                };
            };
        };
    };
    previewSetupTelemetry: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["TelemetryPreviewRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TelemetryPreview"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    ssoDiscovery: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    ssoAuthorize: {
        parameters: {
            query?: {
                client_id?: string;
                code_challenge?: string;
                code_challenge_method?: string;
                /** @description Seconds since the user last signed in after which they sign in again. */
                max_age?: number;
                nonce?: string;
                /**
                 * @description `none` asks for no sign-in page: an error comes back instead.
                 *     `login` asks the user to sign in again, `consent` to be asked again.
                 */
                prompt?: string;
                redirect_uri?: string;
                response_type?: string;
                scope?: string;
                state?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            303: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    listSsoClients: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_SsoClient"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    createSsoClient: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SsoClientInput"];
            };
        };
        responses: {
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoClientSecret"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    updateSsoClient: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                client_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SsoClientUpdate"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoClient"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    rotateSsoSecret: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                client_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoClientSecret"];
                };
            };
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    getSsoConsent: {
        parameters: {
            query: {
                client_id: string;
                scope?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoConsentInfo"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    decideSsoConsent: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SsoConsentDecision"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SsoConsentResult"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    ssoJwks: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": Record<string, never>;
                };
            };
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    ssoToken: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/x-www-form-urlencoded": components["schemas"]["TokenRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TokenResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TokenError"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TokenError"];
                };
            };
        };
    };
    ssoUserinfo: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UserInfo"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    surgeryChecklistItems: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_ChecklistPhaseItems"];
                };
            };
        };
    };
    latestRelease: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": null | components["schemas"]["ReleaseInfo"];
                };
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    searchIcd9cm: {
        parameters: {
            query: {
                limit?: number;
                /** @description Code prefix (`J06`) or words from the description; at least 2 characters. */
                q: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Icd10Code"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    searchIcd10: {
        parameters: {
            query: {
                limit?: number;
                /** @description Code prefix (`J06`) or words from the description; at least 2 characters. */
                q: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["List_Icd10Code"];
                };
            };
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    fhirToken: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/x-www-form-urlencoded": components["schemas"]["FhirTokenRequest"];
            };
        };
        responses: {
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FhirTokenResponse"];
                };
            };
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
}
