//! An older package and an update make the new package.
#![deny(unsafe_code)]

mod common;

use common::{key, open, p, pack, packed, raw};
use rowl_vfs::{Content, Package, PackageError as E, SigningKey, Trust, Update, write_update};

fn trust() -> Trust {
    Trust::Keys(vec![key().verifying_key()])
}

fn update(new: &[u8], older: &[&[u8]]) -> (usize, Vec<u8>) {
    let older: Vec<_> = older
        .iter()
        .map(|old| open(old.to_vec()).unwrap())
        .collect();
    let mut out = Vec::new();
    let older: Vec<_> = older.iter().map(Package::entries).collect();
    let count = write_update(&open(new.to_vec()).unwrap(), &older, &mut out).unwrap();
    (count, out)
}

fn apply(update: &[u8], old: &[u8]) -> Result<Vec<u8>, E> {
    let update = Update::open(update.to_vec(), &trust())?;
    let mut out = Vec::new();
    let mut told = 0;
    assert!(update.apply(&open(old.to_vec())?, &mut out, |more| {
        told += more;
        true
    })?);
    assert_eq!((told, update.len()), (out.len() as u64, out.len() as u64));
    Ok(out)
}

fn film() -> Vec<u8> {
    (0..900_000_u32)
        .flat_map(|at| (at ^ (at << 7)).to_le_bytes())
        .collect()
}

fn versions() -> [Vec<u8>; 3] {
    let film = film();
    let one: Vec<(&str, Content)> = vec![
        ("film.webm", raw(&film)),
        ("gone.txt", raw(b"gone")),
        ("story", packed(b"once upon a time")),
        ("words", packed(b"same")),
    ];
    let two = vec![
        // The same with another name.
        ("films/film.webm", raw(&film)),
        ("story", packed(b"once upon another time")),
        ("words", packed(b"same")),
    ];
    let mut three = two.clone();
    three.push(("a new one", raw(b"new")));
    [pack(&one), pack(&two), pack(&three)]
}

#[test]
fn an_older_package_becomes_the_new_one() {
    let [one, two, three] = versions();
    let (count, small) = update(&two, &[&one]);
    assert_eq!(count, 1);
    assert!(small.len() < 600, "{}", small.len());
    assert!(apply(&small, &one).unwrap() == two);

    // One for both older versions holds what any of them needs.
    let (count, both) = update(&three, &[&one, &two]);
    assert_eq!(count, 2);
    assert!(apply(&both, &one).unwrap() == three);
    assert!(apply(&both, &two).unwrap() == three);
    // It is of no use to nobody, but it does no harm.
    assert!(apply(&both, &three).unwrap() == three);
    let update_of = |bytes: &[u8]| Update::open(bytes.to_vec(), &trust()).unwrap();
    assert!(update_of(&both).is_done(&open(three.clone()).unwrap()));
    assert!(!update_of(&both).is_done(&open(two.clone()).unwrap()));

    // One that is only for the second is not for the first.
    let (_, later) = update(&three, &[&two]);
    assert!(matches!(apply(&later, &one), Err(E::OtherBase)));
    for (count, whole) in [update(&three, &[&pack(&[])]), update(&three, &[])] {
        assert_eq!(count, 4);
        assert!(apply(&whole, &one).unwrap() == three);
    }
}

#[test]
fn an_update_can_be_read_without_an_older_package() {
    let [one, two, _] = versions();
    let (_, small) = update(&two, &[&one]);
    let small = Update::open(small, &trust()).unwrap();
    let new = open(two).unwrap();
    assert_eq!(small.signer(), new.signer());
    assert_eq!(small.entries(), new.entries());
    let story = small.read(&p("story"), 100).unwrap();
    assert_eq!(story.as_deref(), Some(&b"once upon another time"[..]));
    assert!(matches!(
        small.read(&p("story"), 3),
        Err(E::TooLarge { .. })
    ));
    assert!(small.read(&p("words"), 100).unwrap().is_none());
    assert!(matches!(
        small.read(&p("gone.txt"), 100),
        Err(E::NotFound(_))
    ));

    let mut index = Vec::new();
    small.write_index(&mut index).unwrap();
    let index = Update::open(index, &trust()).unwrap();
    assert_eq!(index.entries(), new.entries());
    assert!(index.is_done(&new));
    assert!(index.read(&p("story"), 100).unwrap().is_none());
}

#[test]
fn somebody_may_stop_it() {
    let [one, two, _] = versions();
    let (_, small) = update(&two, &[&one]);
    let small = Update::open(small, &trust()).unwrap();
    let mut out = Vec::new();
    let mut pieces = 0;
    let done = small.apply(&open(one).unwrap(), &mut out, |_| {
        pieces += 1;
        pieces < 3
    });
    assert!(!done.unwrap());
    assert!(out.len() < two.len());
}

#[test]
fn a_damaged_update_makes_no_package() {
    let [one, two, three] = versions();
    let (_, good) = update(&three, &[&one]);
    for end in 0..good.len() {
        assert!(
            Update::open(good[..end].to_vec(), &trust()).is_err(),
            "{end}"
        );
    }
    let mut longer = good.clone();
    longer.push(0);
    assert!(Update::open(longer, &trust()).is_err());
    let mut passed = 0;
    for at in 0..good.len() {
        let mut bad = good.clone();
        bad[at] ^= 1;
        // Whatever comes out, it is found before anybody plays it. A frame of zstd has a bit that
        // means nothing; what is in it is right all the same.
        if let Ok(made) = apply(&bad, &one) {
            let made = open(made).unwrap();
            let same = made.entries().iter().all(|entry| {
                let of = |package: &Package| package.read(entry.path(), 1 << 23).ok();
                of(&made).is_some() && of(&made) == of(&open(three.clone()).unwrap())
            });
            assert_eq!(made.check(1 << 30).is_ok(), same, "{at}");
            passed += usize::from(same);
        }
    }
    assert!(passed <= 1, "{passed}");
    // The same for damage in the older one.
    let mut old = one.clone();
    let film = old.len() / 2;
    old[film] ^= 1;
    assert!(open(old.clone()).unwrap().read(&p("story"), 100).is_ok());
    let (_, small) = update(&two, &[&one]);
    let made = apply(&small, &old).unwrap();
    assert!(matches!(
        open(made).unwrap().check(1 << 30),
        Err(E::Corrupt("content hash"))
    ));
    open(two).unwrap().check(1 << 30).unwrap();
}

#[test]
fn an_update_of_somebody_else_is_refused() {
    let [one, two, _] = versions();
    let (_, small) = update(&two, &[&one]);
    let other = Trust::Keys(vec![SigningKey::from_bytes(&[8; 32]).verifying_key()]);
    assert!(matches!(
        Update::open(small.clone(), &other),
        Err(E::Untrusted(_))
    ));
    assert!(matches!(
        Update::open(two.clone(), &trust()),
        Err(E::NotAPackage)
    ));
    assert!(matches!(
        Package::open(small.clone(), &trust()),
        Err(E::NotAPackage)
    ));
    let mut newer = small;
    newer[7] = 2;
    assert!(matches!(Update::open(newer, &trust()), Err(E::Newer)));
}
