export type VerdictKind = "ALLOW" | "WARN" | "BLOCK";

export interface Verdict {
  verdict: VerdictKind;
  score: number;
  reasons: string[];
  host: string;
  registrable_domain: string;
  matched_brand: string | null;
  source: "daemon" | "offline";
}

/** Yalnızca evet/hayır bayrakları ve marka id'leri — alan değerleri asla. */
export interface DomSignals {
  has_card_field: boolean;
  has_cvv_field: boolean;
  has_expiry_field: boolean;
  has_tckn_field: boolean;
  has_sms_code_field: boolean;
  has_password_field: boolean;
  form_action_external: boolean;
  is_https: boolean;
  brand_hits: string[];
  has_text_input?: boolean;
  scam_phrases?: string[];
  exfil_known_endpoint?: string | null;
  exfil_cross_domain_target?: string | null;
  exfil_sensitive_payload?: boolean;
  visual_dhash?: string | null;
}

export interface ExfilCheckRequest {
  page_url: string;
  target_url: string;
  method: string;
  has_sensitive_payload: boolean;
  page_has_sensitive_form: boolean;
}

export type FieldKind = "CARD" | "CVV" | "EXPIRY" | "TCKN" | "SMS_CODE" | "PASSWORD";
