use super::*;

fn toks(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

#[test]
fn repeated_short_lines_anchor_in_order_not_on_a_far_repeat() {
    // Letra: "amor" / "eres mi vida" / "amor" / "eres mi vida"; el audio las dice dos veces.
    let lines = vec![toks("amor"), toks("eres mi vida"), toks("amor"), toks("eres mi vida")];
    let heard: Vec<String> = "amor eres mi vida amor eres mi vida".split(' ').map(String::from).collect();
    let starts = [1.0, 2.0, 2.5, 3.0, 20.0, 21.0, 21.5, 22.0];
    let out = anchor_lines(&lines, &heard, &starts).unwrap();
    assert_eq!(out, vec![Some(1.0), Some(2.0), Some(20.0), Some(21.0)]);
}

#[test]
fn ignores_extra_heard_words_and_unheard_lines_are_none() {
    let lines = vec![toks("hola mundo bonito"), toks("zzzz qqqq wwww")];
    let heard: Vec<String> = "ruido hola mundo bonito ruido".split(' ').map(String::from).collect();
    let starts = [0.5, 1.0, 1.5, 2.0, 2.5];
    let out = anchor_lines(&lines, &heard, &starts).unwrap();
    assert_eq!(out, vec![Some(1.0), None]);
}

#[test]
fn empty_inputs_return_none() {
    assert!(anchor_lines(&[], &[], &[]).is_none());
}
