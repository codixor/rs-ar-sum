fn main() {
    for t in std::env::args().skip(1) {
        println!("{t} -> {:?}", rs_ar_sum::terms(&t));
    }
}
