use super::*;

fn keeps(from: &str, to: &str) -> bool {
    keeps_credentials(&Url::parse(from).unwrap(), &Url::parse(to).unwrap())
}

#[test]
fn credentials_stay_with_one_origin() {
    assert!(keeps("http://a.test/x", "http://a.test/y"));
    assert!(keeps("http://a.test", "https://a.test"));
    assert!(!keeps("https://a.test", "http://a.test"));
    assert!(!keeps("http://a.test", "http://b.test"));
    assert!(!keeps("http://a.test", "http://sub.a.test"));
    assert!(!keeps("http://a.test:81", "http://a.test:82"));
}

#[test]
fn only_some_redirects_change_the_method() {
    let post_after = |status| redirected_method(status, &Method::POST);

    assert_eq!(post_after(StatusCode::FOUND), Method::GET);
    assert_eq!(post_after(StatusCode::PERMANENT_REDIRECT), Method::POST);
    assert_eq!(redirected_method(StatusCode::SEE_OTHER, &Method::HEAD), Method::HEAD);
}
