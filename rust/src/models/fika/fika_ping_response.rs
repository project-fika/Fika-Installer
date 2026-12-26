use crate::models::enums::fika_ping_result::FikaPingResult;

#[derive(Debug, Clone, Copy)]
pub struct FikaPingResponse {
    pub ping_result: FikaPingResult,
    pub http_status_code: u16,
}

impl FikaPingResponse {
    pub fn new(ping_result: FikaPingResult, http_status_code: u16) -> Self {
        Self {
            ping_result,
            http_status_code,
        }
    }
}
