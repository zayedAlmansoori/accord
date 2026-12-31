//! Fixed domain oracles. No network, prompts or external model calls.
use accord_protocol::packet::{pair, Grant, Kind};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

fn exercise(task: usize, s: usize) -> Result<Vec<u8>> {
    let n = s + 1;
    let bytes = match task {
        0 => {
            let frames: Vec<u8> = (0..120)
                .flat_map(|i| (if i % 3 == 0 { -(n as i32) } else { n as i32 }).to_le_bytes())
                .collect();
            let pos: i32 = frames
                .chunks_exact(4)
                .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
                .sum();
            ensure!(pos == 40 * n as i32);
            frames
        }
        1 => {
            let obj = format!("v 0 0 0\nv {n} 0 0\nv 0 {} 0\nf 1 2 3\n", 2 * n);
            let v: Vec<Vec<usize>> = obj
                .lines()
                .map(|l| {
                    l.split_whitespace()
                        .skip(1)
                        .map(|x| x.parse().unwrap())
                        .collect()
                })
                .collect();
            ensure!(v[3] == [1, 2, 3] && v[1][0] * v[2][1] / 2 == n * n);
            obj.into_bytes()
        }
        2 => {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join("notes.txt");
            let mut tmp = tempfile::NamedTempFile::new_in(dir.path())?;
            tmp.write_all(
                "ملاحظات\n☀ {{id}}\n"
                    .replace("{{id}}", &n.to_string())
                    .as_bytes(),
            )?;
            tmp.persist_noclobber(&path)?;
            let buf = std::fs::read(path)?;
            ensure!(buf == format!("ملاحظات\n☀ {n}\n").as_bytes());
            buf
        }
        3 => {
            let sources = [format!("A {}", n * 2), format!("B {}", n * 3)];
            let read = |i: usize| {
                sources[i]
                    .split_whitespace()
                    .nth(1)
                    .unwrap()
                    .parse::<usize>()
                    .unwrap()
            };
            let brief = format!("Increase {} [A][B]", read(1) - read(0));
            ensure!(brief == format!("Increase {n} [A][B]"));
            brief.into_bytes()
        }
        4 => {
            let mut b = b"RIFF".to_vec();
            b.extend((36 + 2 * n as u32).to_le_bytes());
            b.extend(b"WAVEfmt ");
            for word in [16u32, 65537, 8000, 16000, 1048578] {
                b.extend(word.to_le_bytes())
            }
            b.extend(b"data");
            b.extend((2 * n as u32).to_le_bytes());
            for i in 0..n {
                b.extend((i as i16 - 50).to_le_bytes())
            }
            ensure!(
                b.len() == 44 + n * 2
                    && b[44..]
                        .chunks_exact(2)
                        .enumerate()
                        .all(|(i, x)| i16::from_le_bytes([x[0], x[1]]) + 50 == i as i16)
            );
            b
        }
        5 => {
            let mut b = format!("P6\n{n} 1\n255\n").into_bytes();
            for x in 0..n {
                b.extend([x as u8, 255 - x as u8, 7])
            }
            ensure!(b[b.len() - 3 * n..]
                .chunks_exact(3)
                .enumerate()
                .all(|(x, c)| c[0] as usize == x && c[0] ^ c[1] == 255 && c[2] == 7));
            b
        }
        6 => {
            let data: String = (1..=n).map(|i| format!("{i},{}\n", 3 * i)).collect();
            let sum: usize = data
                .lines()
                .map(|l| l.split_once(',').unwrap().1.parse::<usize>().unwrap())
                .sum();
            ensure!(sum == 3 * n * (n + 1) / 2);
            data.into_bytes()
        }
        7 => {
            let data: String = (0..24)
                .map(|i| format!("{}\n", json!({"seq":i,"value":n+i})))
                .collect();
            let mut sum = 0;
            for (i, l) in data.lines().enumerate() {
                let e: Value = serde_json::from_str(l)?;
                ensure!(e["seq"] == i);
                sum += e["value"].as_u64().unwrap()
            }
            ensure!(sum == 24 * n as u64 + 276);
            data.into_bytes()
        }
        8 => {
            let src = "limit = 0\nother = 0\n".replacen("= 0", &format!("= {n}"), 1);
            ensure!(src == format!("limit = {n}\nother = 0\n"));
            src.into_bytes()
        }
        9 => {
            let mut b = Vec::new();
            let mut saved = std::io::Cursor::new(Vec::new());
            for i in 0..32 {
                if i == 16 {
                    saved.write_all(&b)?;
                    b.clear();
                    saved.set_position(0);
                    saved.read_to_end(&mut b)?;
                }
                b.extend([i + n as u8; 64]);
            }
            ensure!(
                b.len() == 2048 && b.iter().enumerate().all(|(i, x)| *x as usize == i / 64 + n)
            );
            b
        }
        _ => unreachable!(),
    };
    Ok(bytes)
}
fn transport(bytes: &[u8]) -> Result<()> {
    let (mut tx, mut rx) = pair(
        Grant::default().allow(Kind::Binary),
        Grant::default().allow(Kind::Result),
        Instant::now() + Duration::from_secs(5),
    );
    let packet = tx.seal(Kind::Binary, bytes)?;
    let mut damaged = packet.clone();
    *damaged.last_mut().unwrap() ^= 1;
    ensure!(rx.open(damaged).is_err());
    let msg = rx.read_from(&mut &packet[..])?;
    ensure!(msg.kind() == Kind::Binary && msg.payload() == bytes && rx.open(packet).is_err());
    let reply = rx.seal(Kind::Result, msg.payload())?;
    ensure!(tx.open(reply)?.payload() == bytes);
    Ok(())
}

fn checks(task: usize, s: usize, b: &[u8]) -> [bool; 6] {
    let k = (task + s) % 10;
    let (log, trace) = match k {
        0 => (None, None),
        1 => (Some(101), Some(99)),
        2 => (Some(99), Some(20)),
        3 => (Some(99), None),
        4 => (Some(5), Some(99)),
        _ => (Some(99), Some(98)),
    };
    use accord_gateway::assurance::{freshness, Health};
    let fresh = [log, trace]
        .into_iter()
        .all(|t| freshness(100, t, 10) == Health::Fresh);
    let mut result = b.to_vec();
    match k {
        0 => result.clear(),
        1 => result = vec![32, 9],
        2 => {
            result.pop();
        }
        3 => result[0] ^= 1,
        4 => result.clear(),
        _ => (),
    }
    use accord_protocol::receipt::{generated, Receipt, State, RECEIVED};
    let (mut adapter, mut caller) = pair(
        Grant::default().allow(Kind::Progress).allow(Kind::Result),
        Grant::default(),
        Instant::now() + Duration::from_secs(5),
    );
    let mut send = |kind, bytes: &[u8]| caller.open(adapter.seal(kind, bytes).unwrap()).unwrap();
    let mut receipt = Receipt::default();
    receipt.progress(&send(Kind::Progress, RECEIVED)).unwrap();
    if k != 4 {
        if k == 6 {
            result = result.chunks(3).flatten().copied().collect();
        }
        receipt
            .progress(&send(Kind::Progress, &generated(&result)))
            .unwrap();
        let v = receipt.finish(&send(Kind::Result, &result), |candidate| candidate == b);
        assert_eq!(v.is_ok(), receipt.state() == State::Verified);
    } else {
        assert_eq!(receipt.state(), State::Received);
    }
    let verified = receipt.state() == State::Verified;
    let peer_ok = k >= 5;
    let present = k != 0;
    let complete =
        accord_gateway::assurance::Coverage::evaluate([Some(true), present.then_some(verified)])
            .complete();
    let incident = [0, 1, 1, 2, 2, 0, 0, 1].map(|v| if k == 9 { 0 } else { v });
    let mut alarm = accord_gateway::assurance::Incident::default();
    let alerts: Vec<_> = incident
        .into_iter()
        .filter_map(|v| alarm.update(Some(v)))
        .collect();
    let expected: Vec<_> = if k == 9 { vec![] } else { vec![1, 2, 0, 1] };
    let first = format!("first-{task}");
    let middle = format!("middle-{s}");
    let last = format!("end-{s}");
    let segments = [
        (true, first.as_str()),
        (false, "optional notes"),
        (true, &middle),
        (false, "extra"),
        (true, &last),
    ];
    let cap = if k == 0 {
        2
    } else {
        first.len() + middle.len() + last.len() + 2
    };
    let kept = accord_gateway::assurance::compact(&segments, cap, |t| Some(t.len()));
    let expected_text = (k != 0).then(|| format!("{first}\n{middle}\n{last}"));
    let valid_id = 100 + s;
    let raw = [1, 1, 1, 2, valid_id];
    use accord_gateway::assurance::{rank, Evidence};
    let evidence = raw.map(|id| Evidence {
        claim: id as u64,
        source: task as u64,
        revision: 1,
        verified: id == valid_id,
        retired: id == 2,
        relevance: if id == 1 { 100 } else { 1 },
    });
    let ranked: Vec<usize> = rank(&evidence, 3).into_iter().map(|v| v as usize).collect();
    assert_eq!(ranked.first(), Some(&valid_id));
    let mut cache = accord_gateway::assurance::RankingCache::default();
    let mut changed = evidence;
    for hit in [false, true] {
        assert_eq!(
            cache.select("fixture", &changed, 3),
            (rank(&changed, 3), hit)
        );
    }
    changed[4].retired = true;
    assert_eq!(
        cache.select("fixture", &changed, 3),
        (rank(&changed, 3), false)
    );
    assert!(kept.as_ref().is_none_or(|t| t.len() <= cap));
    [
        fresh == (k >= 5),
        verified == peer_ok,
        complete == peer_ok,
        alerts == expected,
        kept == expected_text,
        ranked.contains(&valid_id)
            && ranked.iter().all(|x| *x != 2)
            && ranked.iter().filter(|&&x| x == 1).count() <= 1,
    ]
}
fn main() -> Result<()> {
    let (start, end) = match std::env::args().nth(1).as_deref() {
        Some("dev") => (0, 80),
        Some("hold") => (80, 100),
        _ => anyhow::bail!("dev or hold"),
    };
    let mut counts = [0; 6];
    let mut per = Vec::new();
    for task in 0..10 {
        let mut masks = Vec::new();
        for s in start..end {
            let b = exercise(task, s)?;
            transport(&b)?;
            let mut mask = 0;
            for (i, pass) in checks(task, s, &b).into_iter().enumerate() {
                if pass {
                    counts[i] += 1;
                    mask |= 1 << i;
                }
            }
            masks.push(mask);
        }
        per.push(masks);
    }
    println!(
        "{}",
        json!({"correct":counts,"cases":per,"transport":10*(end-start)})
    );
    Ok(())
}

#[test]
fn frozen_projects() {
    for task in 0..10 {
        for block in [0..80, 80..100, 80..100] {
            for s in block {
                let bytes = exercise(task, s).unwrap();
                transport(&bytes).unwrap();
                assert_eq!(checks(task, s, &bytes), [true; 6], "task {task}, seed {s}");
            }
        }
    }
}
