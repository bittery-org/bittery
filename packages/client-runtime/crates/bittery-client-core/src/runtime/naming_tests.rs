use super::*;

fn naming() -> Naming {
    let known = [
        ("Google Ads", "https://ads.google.com"),
        ("Töpferei", "https://www.tonwerk.example/login"),
    ];
    Naming::of(known.into_iter())
}

#[test]
fn a_name_leads_to_its_website_and_a_website_to_its_name() {
    let naming = naming();
    for (name, website) in [
        ("Netflix", "netflix.com"),
        ("My netflix account", "netflix.com"),
        ("Netflixen", ""),
        ("töpferei", "tonwerk.example"),
        ("Google Ads", "ads.google.com"),
        ("Google", "google.com"),
    ] {
        assert_eq!(naming.website_for(name), website, "{name}");
    }
    for (website, name) in [
        ("https://www.netflix.com/browse", "Netflix"),
        ("account.proton.me", "Proton"),
        ("garden.example", "Garden"),
        ("garden", ""),
    ] {
        assert_eq!(naming.name_for(website), name, "{website}");
    }
}

#[test]
fn an_address_is_only_complete_with_its_ending() {
    assert!(is_website("netflix.com"));
    for text in [
        "netflix.c",
        "192.168.0.1",
        "Dr. House",
        ".com",
        "",
        "a..com",
    ] {
        assert!(!is_website(text), "{text}");
    }
}

#[test]
fn the_addresses_used_in_this_vault_come_first() {
    let logins = [
        ("me@home.example", "private"),
        ("me@home.example", "private"),
        ("shop@work.example", "work"),
        ("lena", "work"),
    ];
    let most = |vault| frequent_addresses(logins.into_iter(), vault);
    assert_eq!(most("work"), ["shop@work.example", "me@home.example"]);
    assert_eq!(most("private")[0], "me@home.example");
}

#[test]
fn one_line_says_what_another_one_could_be() {
    let naming = naming();
    let guess = |line| suggestions(&line, &naming);
    let text = |text: &str| text.to_owned();
    let website = guess(WrittenLine::LoginTitle {
        text: text("netflix.com"),
    });
    assert_eq!(website.title.as_deref(), Some("Netflix"));
    assert_eq!(website.website.as_deref(), Some("netflix.com"));
    let name = guess(WrittenLine::LoginTitle {
        text: text("Bakery"),
    });
    assert_eq!((name.title, name.website.as_deref()), (None, Some("")));
    for (number, title) in [
        ("4242 4242", "Visa"),
        ("4242 4242 4242 4242", "Visa 4242"),
        ("3782 822463 10005", "American Express 0005"),
        ("9", ""),
    ] {
        let card = guess(WrittenLine::CardNumber { text: text(number) });
        assert_eq!(card.title.as_deref(), Some(title));
    }
    let person = guess(WrittenLine::IdentityTitle {
        text: text("Lena Maria Brandt"),
    });
    assert_eq!(person.first_name.as_deref(), Some("Lena Maria"));
    assert_eq!(person.last_name.as_deref(), Some("Brandt"));
    let person = guess(WrittenLine::PersonName {
        first_name: text("Lena"),
        last_name: text(""),
    });
    assert_eq!(person.title.as_deref(), Some("Lena"));
}
