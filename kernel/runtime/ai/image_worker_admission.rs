//! Image jobs leave the first six APs available to existing native services.
// ------------------------=
// FUNC: eligible
// DESC: Excludes the existing speech owner and maximum helper cohort from optional image compute leases.
// ------------------=
pub const fn eligible(mut ready: usize) -> usize {
    let mut reserved=0;
    while reserved<6 && ready!=0 {ready&=ready-1;reserved+=1;}
    ready
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: never_borrows_the_existing_service_cohort
    // DESC: Asserts image eligibility remains empty on small systems and excludes six live APs even with sparse CPU masks.
    // ------------------=
    #[test]
    fn never_borrows_the_existing_service_cohort() {
        for n in 0..=6 {assert_eq!(eligible((1usize<<n)-1),0);}
        assert_eq!(eligible(0xff),0xc0);
        assert_eq!(eligible(0xaaaa),0xa000);
        assert_eq!(eligible(usize::MAX).count_ones(),usize::BITS-6);
    }
}
