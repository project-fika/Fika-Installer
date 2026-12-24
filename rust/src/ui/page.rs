use crate::utils::con_utils::ConUtils;

pub trait Page {
    fn on_show(&mut self);

    fn show(&mut self) {
        let page_start_pos = ConUtils::cursor_top();
        self.on_show();
        let current_pos = ConUtils::cursor_top();
        ConUtils::clear_rows(page_start_pos, current_pos);
    }
}
