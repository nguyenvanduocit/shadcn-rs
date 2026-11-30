fn main() {
    let _ = shadcn::input_otp().child(shadcn::input_otp_group([shadcn::pin_input_slot(0)]));
}
