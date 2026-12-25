use findsyoujobs_sources::posting::JobType;

#[test]
fn a_job_type_is_read_from_the_words_each_source_uses() {
    use JobType::{Contract, FullTime, Internship, Other, PartTime, PerDiem, Temporary, Volunteer};
    for (text, named) in [
        ("FullTime", vec![FullTime]),
        ("Full-Time", vec![FullTime]),
        ("FULL_TIME", vec![FullTime]),
        ("fulltime_permanent", vec![FullTime]),
        ("permanent part-time", vec![PartTime]),
        ("Full-time or part-time", vec![FullTime, PartTime]),
        ("Internship/Co-op", vec![Internship]),
        ("full-time intern", vec![Internship]),
        ("Freelance", vec![Contract]),
        ("fixed_term full-time", vec![Temporary]),
        ("Volunteer", vec![Volunteer]),
        ("PER_DIEM", vec![PerDiem]),
        ("OTHER", vec![Other]),
        ("International", vec![]),
        ("Permanent", vec![]),
        ("", vec![]),
    ] {
        assert_eq!(JobType::from_text(text), named, "{text}");
    }
}
