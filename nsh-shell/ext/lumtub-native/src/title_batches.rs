//! Titles of a list translated several to a request, a line each. A page of
//! titles sent one by one is what free services answer "too many requests".

use std::collections::BTreeMap;
use std::future::Future;

use crate::translate_services::{Done, Failure};

/// The most titles in one request: few enough that the first of a page are
/// not kept waiting for the last.
const MOST: usize = 16;
/// Requests that fail one after another before the rest of a batch is given
/// up: enough to find the one title a service refuses among [MOST], few
/// when it refuses them all.
const MOST_FAILURES: usize = 6;

/// `titles` (each with its language where it is sure, the one it is in) by
/// request: at most [MOST] and `length` characters each, and one language
/// each, as some services tell the language of a request, not of a line.
/// Those of no sure language go together only when `mixes`, by themselves
/// otherwise. One pass over the titles.
pub(crate) fn batches(
    titles: &[(String, Option<String>)],
    length: usize,
    mixes: bool,
) -> Vec<Vec<usize>> {
    let mut done = Vec::new();
    let mut open: BTreeMap<Option<&str>, (Vec<usize>, usize)> = BTreeMap::new();
    for (i, (title, language)) in titles.iter().enumerate() {
        if language.is_none() && !mixes {
            done.push(vec![i]);
            continue;
        }
        let size = title.chars().count() + 1;
        let (batch, used) = open.entry(language.as_deref()).or_default();
        if batch.len() == MOST || (!batch.is_empty() && *used + size > length) {
            done.push(std::mem::take(batch));
            *used = 0;
        }
        batch.push(i);
        *used += size;
    }
    done.extend(open.into_values().map(|(batch, _)| batch));
    done.retain(|batch| !batch.is_empty());
    done
}

/// What `ask` makes of `titles`, in their order. A request that fails is
/// asked again in halves, so that one title a service refuses does not
/// leave the others untranslated; a service that is busy is not asked
/// again. Titles whose lines came back joined or split are asked alone.
pub(crate) async fn translate<F, Fut>(titles: &[String], ask: F) -> Vec<Done<String>>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Done<String>>,
{
    let mut out: Vec<Done<String>> = vec![Err(Failure::unrecognized()); titles.len()];
    let mut parts: Vec<_> = std::iter::once(0..titles.len()).collect();
    let mut failures = 0;
    let mut given_up: Option<Failure> = None;
    while let Some(part) = parts.pop() {
        if let Some(failure) = &given_up {
            out[part].fill(Err(failure.clone()));
            continue;
        }
        let half = part.start + part.len() / 2;
        match ask(titles[part.clone()].join("\n")).await {
            Ok(answer) if part.len() == 1 => {
                failures = 0;
                out[part.start] = Ok(answer);
            }
            Ok(answer) => {
                failures = 0;
                let lines: Vec<&str> = answer.trim_end().split('\n').collect();
                if lines.len() == part.len() && lines.iter().all(|l| !l.trim().is_empty()) {
                    for (i, line) in part.zip(lines) {
                        out[i] = Ok(line.trim().to_owned());
                    }
                } else {
                    parts.extend(part.rev().map(|i| i..i + 1));
                }
            }
            Err(failure) => {
                failures += 1;
                if part.len() > 1 && !failure.busy {
                    parts.push(half..part.end);
                    parts.push(part.start..half);
                } else {
                    out[part].fill(Err(failure.clone()));
                }
                if failure.busy || failures == MOST_FAILURES {
                    given_up = Some(failure);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn titles(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("title {i}")).collect()
    }

    /// `text` with each line marked as translated.
    fn marked(text: &str) -> String {
        text.split('\n')
            .map(|l| format!("<{l}>"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The answers to `count` titles by `answer`, and the requests made.
    fn asked(count: usize, answer: impl Fn(&str) -> Done<String>) -> (Vec<Done<String>>, usize) {
        let requests = Cell::new(0);
        let out = lumtub_net::http::runtime().block_on(translate(&titles(count), |text| {
            requests.set(requests.get() + 1);
            std::future::ready(answer(&text))
        }));
        (out, requests.get())
    }

    #[test]
    fn a_page_of_titles_is_a_few_requests() {
        let page: Vec<(String, Option<String>)> = titles(40)
            .into_iter()
            .map(|t| (t, Some("en".to_owned())))
            .collect();
        let sizes = |length, mixes| -> Vec<usize> {
            batches(&page, length, mixes).iter().map(Vec::len).collect()
        };
        assert_eq!(sizes(1000, false), [16, 16, 8]);
        // "title 0" and its line end are 8 characters.
        assert_eq!(sizes(80, false)[0], 10);
        assert!(batches(&[], 1000, false).is_empty());
    }

    #[test]
    fn each_language_goes_by_itself() {
        let of = |title: &str, language: Option<&str>| {
            (title.to_owned(), language.map(ToOwned::to_owned))
        };
        let page = [
            of("one", Some("en")),
            of("uno", Some("it")),
            of("OK 1", None),
            of("two", Some("en")),
            of("OK 2", None),
        ];
        assert_eq!(
            batches(&page, 1000, false),
            [vec![2], vec![4], vec![0, 3], vec![1]]
        );
        assert_eq!(
            batches(&page, 1000, true),
            [vec![2, 4], vec![0, 3], vec![1]]
        );
    }

    #[test]
    fn a_batch_is_one_request() {
        let (out, requests) = asked(16, |text| Ok(marked(text)));
        assert_eq!(requests, 1);
        assert_eq!(out[15].as_deref(), Ok("<title 15>"));
    }

    #[test]
    fn a_busy_service_is_not_asked_again() {
        let (out, requests) = asked(16, |_| Err(Failure::busy()));
        assert_eq!(requests, 1);
        assert!(out.iter().all(|t| t.as_ref().is_err_and(|e| e.busy)));
    }

    #[test]
    fn one_refused_title_leaves_the_others_translated() {
        for refused in [0, 7, 15] {
            let name = format!("title {refused}");
            let (out, requests) = asked(16, |text| {
                if text.split('\n').any(|l| l == name) {
                    Err(Failure::unrecognized())
                } else {
                    Ok(marked(text))
                }
            });
            assert_eq!(requests, 9);
            let failed: Vec<usize> = (0..16).filter(|&i| out[i].is_err()).collect();
            assert_eq!(failed, [refused]);
        }
    }

    #[test]
    fn a_service_that_fails_is_soon_given_up() {
        let (out, requests) = asked(16, |_| Err(Failure::network()));
        assert_eq!(requests, MOST_FAILURES);
        assert!(out.iter().all(|t| *t == Err(Failure::network())));
    }

    #[test]
    fn joined_lines_are_asked_alone() {
        let (out, requests) = asked(3, |text| Ok(marked(text).replace('\n', " ")));
        assert_eq!(requests, 4);
        assert_eq!(out[1].as_deref(), Ok("<title 1>"));
    }
}
