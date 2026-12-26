//! Measure list validation separately from item extraction and inspection.

use std::hint::black_box;
use std::net::Ipv4Addr;

use benches::counting::{Counting, allocations};
use criterion::{Criterion, criterion_group, criterion_main};
use oxirush_s1ap::{Error, build_s1ap, ie, inspect, s1ap::*, tree};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// These exercise the ASN.1 size constraint. They reuse bearer ID 5 and do
// not represent 256 distinct bearers assigned to a single UE.
fn response(count: usize, wrong: Option<usize>) -> Result<Vec<u8>, Error> {
    let item = ERABSetupItemBearerSURes {
        e_rab_id: ERABID(5),
        transport_layer_address: Ipv4Addr::LOCALHOST.into(),
        gtp_teid: GTPTEID([0, 0, 0, 1]),
        ie_extensions: None,
    };
    let mut list = ERABSetupListBearerSURes::from_items(std::iter::repeat_n(item, count))?;
    if let Some(position) = wrong {
        list.0[position].id = ID_E_RABSETUP_ITEM_CTXT_SURES;
        list.0[position].criticality = Criticality::Reject;
    }
    build_s1ap!(
        ERABSetupResponse,
        MME_UE_S1AP_ID(1),
        eNB_UE_S1AP_ID(7),
        E_RABSetupListBearerSURes(list),
    )?
    .encode()
}

fn items(pdu: &S1APPDU<'_>) -> Result<usize, Error> {
    let mut count = 0;
    for item in pdu.items::<ie::E_RABSetupListBearerSURes>() {
        black_box(item?);
        count += 1;
    }
    Ok(count)
}

fn measure<T>(criterion: &mut Criterion, name: &str, mut operation: impl FnMut() -> T) {
    let [count, bytes, peak] = allocations(|| {
        black_box(operation());
    });
    println!("{name}: {count} allocations, {bytes} bytes, peak {peak} bytes");
    criterion.bench_function(name, |b| b.iter(&mut operation));
}

fn lists(criterion: &mut Criterion) {
    let path = "/s1ap/E-RABSetupListBearerSURes/0/E-RABSetupItemBearerSURes/gTP-TEID";
    let compiled = tree::Path::new(path).unwrap();
    for count in [1, 16, 256] {
        for (case, wrong) in [
            ("valid", None),
            ("first", Some(0)),
            ("last", Some(count - 1)),
        ] {
            if count == 1 && case == "last" {
                continue;
            }
            let wire = response(count, wrong).unwrap();
            let pdu = S1APPDU::decode(&wire).unwrap();
            let label = format!("erab/{count}/{case}");
            let checked = || {
                let deviations = black_box(&pdu).check().unwrap();
                if deviations.iter().any(|d| d.rejects()) {
                    return None;
                }
                Some(items(&pdu).unwrap())
            };
            assert_eq!(checked(), wrong.is_none().then_some(count));
            assert_eq!(items(&pdu).ok(), checked());
            assert!(pdu.check_structure().unwrap().is_empty());

            measure(criterion, &format!("{label}/structure"), || {
                black_box(&pdu).check_structure().unwrap()
            });
            measure(criterion, &format!("{label}/check"), || {
                black_box(&pdu).check().unwrap()
            });
            measure(criterion, &format!("{label}/items"), || {
                items(black_box(&pdu))
            });
            measure(criterion, &format!("{label}/check-and-items"), checked);
            if wrong.is_some() {
                continue;
            }

            assert_eq!(pdu.select_at(&compiled).unwrap(), [tree!(1)]);
            measure(criterion, &format!("{label}/select"), || {
                black_box(&pdu).select_at(&compiled).unwrap()
            });
            let edit = || {
                let mut tree = black_box(&pdu).to_tree();
                inspect::set(&mut tree, path, tree!(2)).unwrap();
                S1APPDU::from_tree(&tree).unwrap()
            };
            let mut changed = pdu.clone();
            changed.set_at(&compiled, tree!(2)).unwrap();
            assert_eq!(changed, edit());
            measure(criterion, &format!("{label}/edit-tree"), edit);
            measure(criterion, &format!("{label}/set-at"), || {
                let mut changed = black_box(&pdu).clone();
                changed.set_at(&compiled, tree!(2)).unwrap();
                changed
            });
        }
    }
}

criterion_group!(benches_for_erab, lists);
criterion_main!(benches_for_erab);
