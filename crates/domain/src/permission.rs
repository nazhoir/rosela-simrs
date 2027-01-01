// SPDX-License-Identifier: AGPL-3.0-or-later
//! Permissions use the form `module.resource.action` (for example
//! `core.unit.manage`). The full catalogue is seeded by the database
//! migrations; this module only validates the shape and lists the codes the
//! server checks.

/// Permission codes checked by use cases.
pub mod codes {
    pub const FACILITY_READ: &str = "core.facility.read";
    pub const FACILITY_CREATE: &str = "core.facility.create";
    /// Update the whole installation, which every facility on it shares.
    pub const SYSTEM_UPDATE: &str = "core.system.update";
    pub const UNIT_READ: &str = "core.unit.read";
    pub const UNIT_MANAGE: &str = "core.unit.manage";
    pub const EMPLOYEE_READ: &str = "core.employee.read";
    pub const EMPLOYEE_MANAGE: &str = "core.employee.manage";
    pub const TARIFF_READ: &str = "core.tariff.read";
    pub const TARIFF_MANAGE: &str = "core.tariff.manage";
    pub const USER_READ: &str = "iam.user.read";
    pub const USER_MANAGE: &str = "iam.user.manage";
    pub const ROLE_MANAGE: &str = "iam.role.manage";
    pub const DEVICE_MANAGE: &str = "iam.device.manage";
    pub const AUDIT_READ: &str = "audit.event.read";
    pub const TERMINOLOGY_READ: &str = "terminology.code.read";
    pub const TELEMETRY_MANAGE: &str = "telemetry.setting.manage";
    pub const SCHEDULE_MANAGE: &str = "core.schedule.manage";
    pub const PATIENT_READ: &str = "patient.patient.read";
    pub const PATIENT_MANAGE: &str = "patient.patient.manage";
    pub const BIRTH_MANAGE: &str = "patient.birth.manage";
    pub const DEATH_MANAGE: &str = "patient.death.manage";
    pub const VISIT_READ: &str = "visit.visit.read";
    pub const VISIT_MANAGE: &str = "visit.visit.manage";
    pub const REFERRAL_MANAGE: &str = "visit.referral.manage";
    pub const QUEUE_MANAGE: &str = "visit.queue.manage";
    pub const TICKET_MANAGE: &str = "visit.ticket.manage";
    pub const EMR_READ: &str = "emr.record.read";
    pub const CONSULTATION_REQUEST: &str = "emr.consultation.request";
    pub const CONSULTATION_ANSWER: &str = "emr.consultation.answer";
    pub const FILE_MANAGE: &str = "emr.file.manage";
    pub const IMMUNIZATION_WRITE: &str = "emr.immunization.write";
    pub const VITAL_RECORD: &str = "emr.vital.record";
    pub const NOTE_WRITE: &str = "emr.note.write";
    pub const FORM_RECORD: &str = "emr.form.record";
    pub const CONSENT_RECORD: &str = "emr.consent.record";
    pub const QUALITY_CREATE: &str = "quality.record.create";
    pub const QUALITY_READ: &str = "quality.record.read";
    pub const QUALITY_MANAGE: &str = "quality.record.manage";
    pub const PHRASE_MANAGE: &str = "emr.phrase.manage";
    pub const DIAGNOSIS_WRITE: &str = "emr.diagnosis.write";
    pub const MEDICATION_READ: &str = "emr.medication.read";
    pub const MEDICATION_WRITE: &str = "emr.medication.write";
    pub const PROCEDURE_WRITE: &str = "emr.procedure.write";
    pub const PRESCRIPTION_WRITE: &str = "emr.prescription.write";
    pub const ALLERGY_WRITE: &str = "emr.allergy.write";
    pub const DRUG_READ: &str = "pharmacy.drug.read";
    pub const DRUG_MANAGE: &str = "pharmacy.drug.manage";
    pub const PHARMACY_READ: &str = "pharmacy.prescription.read";
    pub const SALE_READ: &str = "pharmacy.sale.read";
    pub const SALE_MANAGE: &str = "pharmacy.sale.manage";
    pub const DISPENSE: &str = "pharmacy.prescription.dispense";
    pub const INVOICE_READ: &str = "billing.invoice.read";
    pub const INVOICE_MANAGE: &str = "billing.invoice.manage";
    pub const INVOICE_VOID: &str = "billing.invoice.void";
    pub const TARIFF_ASSIGN: &str = "billing.tariff.assign";
    pub const ADJUSTMENT_MANAGE: &str = "billing.adjustment.manage";
    pub const DEPOSIT_MANAGE: &str = "billing.deposit.manage";
    pub const GUARANTOR_MANAGE: &str = "billing.guarantor.manage";
    pub const RECEIVABLE_READ: &str = "billing.receivable.read";
    pub const RECEIVABLE_MANAGE: &str = "billing.receivable.manage";
    pub const RECEIVABLE_APPROVE: &str = "billing.receivable.approve";
    pub const GATEWAY_MANAGE: &str = "billing.gateway.manage";
    pub const RECONCILE: &str = "billing.statement.reconcile";
    pub const ACCOUNT_MANAGE: &str = "finance.account.manage";
    pub const JOURNAL_WRITE: &str = "finance.journal.write";
    pub const FINANCE_REPORT: &str = "finance.report.read";
    pub const PAYABLE_READ: &str = "finance.payable.read";
    pub const PAYABLE_MANAGE: &str = "finance.payable.manage";
    pub const PAYABLE_VALIDATE: &str = "finance.payable.validate";
    pub const TRANSFER_APPROVE: &str = "finance.transfer.approve";
    pub const FEE_READ: &str = "finance.fee.read";
    pub const FEE_MANAGE: &str = "finance.fee.manage";
    pub const CASH_MANAGE: &str = "finance.cash.manage";
    pub const COST_REQUEST: &str = "finance.cost_request.create";
    pub const COST_APPROVE: &str = "finance.cost_request.approve";
    pub const PERIOD_CLOSE: &str = "finance.period.close";
    pub const SATUSEHAT_READ: &str = "integration.satusehat.read";
    pub const SATUSEHAT_MANAGE: &str = "integration.satusehat.manage";
    pub const STOCK_READ: &str = "pharmacy.stock.read";
    pub const STOCK_REQUEST: &str = "pharmacy.stock.request";
    pub const RECEIPT_VERIFY: &str = "pharmacy.receipt.verify";
    pub const STOCK_MANAGE: &str = "pharmacy.stock.manage";
    pub const LAB_TEST_MANAGE: &str = "lab.test.manage";
    pub const LAB_ORDER_CREATE: &str = "lab.order.create";
    pub const LAB_ORDER_READ: &str = "lab.order.read";
    pub const LAB_RESULT_WRITE: &str = "lab.result.write";
    pub const LAB_RESULT_VALIDATE: &str = "lab.result.validate";
    pub const ENVLAB_MANAGE: &str = "envlab.sample.manage";
    pub const ENVLAB_VALIDATE: &str = "envlab.result.validate";
    pub const ENVLAB_PAYMENT: &str = "envlab.payment.record";
    pub const LETTER_READ: &str = "office.letter.read";
    pub const LETTER_MANAGE: &str = "office.letter.manage";
    pub const PARKING_MANAGE: &str = "office.parking.manage";
    pub const FOLDER_READ: &str = "filing.folder.read";
    pub const FOLDER_MANAGE: &str = "filing.folder.manage";
    pub const RETENTION_MANAGE: &str = "filing.retention.manage";
    pub const BLOOD_READ: &str = "blood.stock.read";
    pub const BLOOD_MANAGE: &str = "blood.bank.manage";
    pub const RAD_EXAM_MANAGE: &str = "radiology.exam.manage";
    pub const RAD_ORDER_CREATE: &str = "radiology.order.create";
    pub const RAD_ORDER_READ: &str = "radiology.order.read";
    pub const RAD_PERFORM: &str = "radiology.exam.perform";
    pub const RAD_REPORT_WRITE: &str = "radiology.report.write";
    pub const ER_ARRIVAL: &str = "emergency.arrival.register";
    pub const ER_TRIAGE: &str = "emergency.triage.record";
    pub const ER_DISPOSITION: &str = "emergency.disposition.record";
    pub const BPJS_MANAGE: &str = "integration.bpjs.manage";
    /// Sisrute and SIRS Online.
    pub const KEMKES_MANAGE: &str = "integration.kemkes.manage";
    pub const INHEALTH_MANAGE: &str = "integration.inhealth.manage";
    pub const INHEALTH_LETTER_MANAGE: &str = "inhealth.letter.manage";
    pub const PCARE_MANAGE: &str = "bpjs.pcare.manage";
    pub const BPJS_PARTICIPANT_READ: &str = "bpjs.participant.read";
    pub const BPJS_SEP_MANAGE: &str = "bpjs.sep.manage";
    pub const BPJS_CONTROL_CREATE: &str = "bpjs.control.create";
    pub const ASSET_READ: &str = "asset.asset.read";
    pub const ASSET_MANAGE: &str = "asset.asset.manage";
    pub const ASSET_WORK_REQUEST: &str = "asset.work.request";
    pub const ASSET_WORK_MANAGE: &str = "asset.work.manage";
    pub const LIBRARY_READ: &str = "library.title.read";
    /// Run the library: titles, members, loans and fines.
    pub const LIBRARY_MANAGE: &str = "library.loan.manage";
    pub const SHOP_READ: &str = "shop.sale.read";
    pub const SHOP_SELL: &str = "shop.sale.manage";
    /// Set prices and members of the shop.
    pub const SHOP_PRICE: &str = "shop.price.manage";
    pub const SUPPLY_READ: &str = "supply.stock.read";
    pub const SUPPLY_MANAGE: &str = "supply.stock.manage";
    pub const SUPPLY_REQUEST: &str = "supply.request.create";
    pub const SUPPLY_APPROVE: &str = "supply.document.approve";
    pub const REPORT_STATISTICS: &str = "report.statistics.read";
    pub const WARD_MANAGE: &str = "inpatient.ward.manage";
    pub const ADMISSION_MANAGE: &str = "inpatient.admission.manage";
    pub const DISCHARGE_RECORD: &str = "inpatient.discharge.record";
    pub const THEATRE_MANAGE: &str = "surgery.theatre.manage";
    pub const SURGERY_BOOK: &str = "surgery.booking.manage";
    pub const SURGERY_CHECKLIST: &str = "surgery.checklist.record";
    pub const SURGERY_REPORT: &str = "surgery.report.write";
    pub const DIET_MANAGE: &str = "nutrition.diet.manage";
    pub const DIET_ORDER: &str = "nutrition.order.write";
    pub const MEAL_SERVE: &str = "nutrition.meal.serve";
    pub const NUTRITION_SCREEN: &str = "nutrition.screening.record";
    pub const NUTRITION_CARE: &str = "nutrition.care.write";
    pub const CLAIM_READ: &str = "claim.claim.read";
    pub const CLAIM_CODE: &str = "claim.claim.code";
    pub const CLAIM_SUBMIT: &str = "claim.claim.submit";
    pub const EKLAIM_MANAGE: &str = "claim.setting.manage";
    pub const HR_RECORD: &str = "hr.attendance.record";
    pub const HR_READ: &str = "hr.attendance.read";
    pub const ROSTER_MANAGE: &str = "hr.roster.manage";
    pub const CLOCK_MANAGE: &str = "hr.clock.manage";
    pub const PERSONNEL_READ: &str = "hr.personnel.read";
    pub const PERSONNEL_MANAGE: &str = "hr.personnel.manage";
    pub const PAYROLL_MANAGE: &str = "hr.payroll.manage";
    pub const LEAVE_APPROVE: &str = "hr.leave.approve";
    pub const PORTAL_MANAGE: &str = "portal.access.manage";
    pub const PORTAL_ANSWER: &str = "portal.message.answer";
    pub const ANNOUNCEMENT_MANAGE: &str = "portal.announcement.manage";
    pub const SSO_CLIENT_MANAGE: &str = "iam.sso_client.manage";
    pub const FHIR_CLIENT_MANAGE: &str = "fhir.client.manage";

    /// Every code above, used by tests that compare against the seed data.
    pub const ALL: &[&str] = &[
        FACILITY_READ,
        FACILITY_CREATE,
        SYSTEM_UPDATE,
        UNIT_READ,
        UNIT_MANAGE,
        EMPLOYEE_READ,
        EMPLOYEE_MANAGE,
        TARIFF_READ,
        TARIFF_MANAGE,
        USER_READ,
        USER_MANAGE,
        ROLE_MANAGE,
        DEVICE_MANAGE,
        AUDIT_READ,
        TERMINOLOGY_READ,
        TELEMETRY_MANAGE,
        SCHEDULE_MANAGE,
        PATIENT_READ,
        PATIENT_MANAGE,
        BIRTH_MANAGE,
        DEATH_MANAGE,
        VISIT_READ,
        VISIT_MANAGE,
        REFERRAL_MANAGE,
        QUEUE_MANAGE,
        TICKET_MANAGE,
        EMR_READ,
        CONSULTATION_REQUEST,
        CONSULTATION_ANSWER,
        FILE_MANAGE,
        IMMUNIZATION_WRITE,
        VITAL_RECORD,
        NOTE_WRITE,
        FORM_RECORD,
        CONSENT_RECORD,
        QUALITY_CREATE,
        QUALITY_READ,
        QUALITY_MANAGE,
        PHRASE_MANAGE,
        DIAGNOSIS_WRITE,
        MEDICATION_READ,
        MEDICATION_WRITE,
        PROCEDURE_WRITE,
        PRESCRIPTION_WRITE,
        ALLERGY_WRITE,
        DRUG_READ,
        DRUG_MANAGE,
        PHARMACY_READ,
        DISPENSE,
        SALE_READ,
        SALE_MANAGE,
        INVOICE_READ,
        INVOICE_MANAGE,
        INVOICE_VOID,
        TARIFF_ASSIGN,
        ADJUSTMENT_MANAGE,
        DEPOSIT_MANAGE,
        GUARANTOR_MANAGE,
        RECEIVABLE_READ,
        RECEIVABLE_MANAGE,
        RECEIVABLE_APPROVE,
        GATEWAY_MANAGE,
        RECONCILE,
        ACCOUNT_MANAGE,
        JOURNAL_WRITE,
        FINANCE_REPORT,
        PAYABLE_READ,
        PAYABLE_MANAGE,
        PAYABLE_VALIDATE,
        TRANSFER_APPROVE,
        FEE_READ,
        FEE_MANAGE,
        CASH_MANAGE,
        COST_REQUEST,
        COST_APPROVE,
        PERIOD_CLOSE,
        SATUSEHAT_READ,
        SATUSEHAT_MANAGE,
        STOCK_READ,
        STOCK_REQUEST,
        RECEIPT_VERIFY,
        STOCK_MANAGE,
        LAB_TEST_MANAGE,
        LAB_ORDER_CREATE,
        LAB_ORDER_READ,
        LAB_RESULT_WRITE,
        LAB_RESULT_VALIDATE,
        ENVLAB_MANAGE,
        ENVLAB_VALIDATE,
        ENVLAB_PAYMENT,
        LETTER_READ,
        LETTER_MANAGE,
        PARKING_MANAGE,
        FOLDER_READ,
        FOLDER_MANAGE,
        RETENTION_MANAGE,
        BLOOD_READ,
        BLOOD_MANAGE,
        RAD_EXAM_MANAGE,
        RAD_ORDER_CREATE,
        RAD_ORDER_READ,
        RAD_PERFORM,
        RAD_REPORT_WRITE,
        ER_ARRIVAL,
        ER_TRIAGE,
        ER_DISPOSITION,
        BPJS_MANAGE,
        KEMKES_MANAGE,
        INHEALTH_MANAGE,
        INHEALTH_LETTER_MANAGE,
        PCARE_MANAGE,
        BPJS_PARTICIPANT_READ,
        BPJS_SEP_MANAGE,
        BPJS_CONTROL_CREATE,
        ASSET_READ,
        ASSET_MANAGE,
        ASSET_WORK_REQUEST,
        ASSET_WORK_MANAGE,
        LIBRARY_READ,
        LIBRARY_MANAGE,
        SHOP_READ,
        SHOP_SELL,
        SHOP_PRICE,
        SUPPLY_READ,
        SUPPLY_MANAGE,
        SUPPLY_REQUEST,
        SUPPLY_APPROVE,
        REPORT_STATISTICS,
        WARD_MANAGE,
        ADMISSION_MANAGE,
        DISCHARGE_RECORD,
        THEATRE_MANAGE,
        SURGERY_BOOK,
        SURGERY_CHECKLIST,
        SURGERY_REPORT,
        DIET_MANAGE,
        DIET_ORDER,
        MEAL_SERVE,
        NUTRITION_SCREEN,
        NUTRITION_CARE,
        CLAIM_READ,
        CLAIM_CODE,
        CLAIM_SUBMIT,
        EKLAIM_MANAGE,
        HR_RECORD,
        HR_READ,
        ROSTER_MANAGE,
        CLOCK_MANAGE,
        PERSONNEL_READ,
        PERSONNEL_MANAGE,
        PAYROLL_MANAGE,
        LEAVE_APPROVE,
        PORTAL_MANAGE,
        PORTAL_ANSWER,
        ANNOUNCEMENT_MANAGE,
        SSO_CLIENT_MANAGE,
        FHIR_CLIENT_MANAGE,
    ];
}

/// Returns true when `code` has three lower-case dot-separated segments.
pub fn is_valid_code(code: &str) -> bool {
    let parts: Vec<&str> = code.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_codes_are_well_formed() {
        for code in codes::ALL {
            assert!(is_valid_code(code), "{code}");
        }
        assert!(!is_valid_code("emr.read"));
        assert!(!is_valid_code("Core.unit.read"));
    }
}
