use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SentimentPolarity {
    Positive,
    Neutral,
    Negative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentimentAnalysis {
    pub polarity: SentimentPolarity,
    pub score: i32,
    pub positive_matches: u32,
    pub negative_matches: u32,
    pub toxic_terms: u32,
    pub is_toxic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventReview {
    pub review_id: String,
    pub event_id: String,
    pub attendee_id: String,
    pub rating: Option<u8>,
    pub text: String,
    pub submitted_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentimentSummary {
    pub event_id: String,
    pub review_count: u32,
    pub average_score: i32,
    pub positive_count: u32,
    pub neutral_count: u32,
    pub negative_count: u32,
    pub toxic_count: u32,
    pub common_praise: Vec<String>,
    pub common_complaints: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Default)]
pub struct EventReviewStore {
    reviews: Vec<EventReview>,
}

const POSITIVE_TERMS: &[&str] = &[
    "amazing",
    "awesome",
    "best",
    "brilliant",
    "clean",
    "comfortable",
    "enjoy",
    "enjoyed",
    "excellent",
    "exciting",
    "fantastic",
    "favorite",
    "favourite",
    "friendly",
    "fun",
    "good",
    "great",
    "happy",
    "helpful",
    "incredible",
    "love",
    "loved",
    "organized",
    "organised",
    "perfect",
    "pleasant",
    "recommend",
    "safe",
    "smooth",
    "superb",
    "thanks",
    "thank",
    "vibrant",
    "wonderful",
    "worth",
];

const NEGATIVE_TERMS: &[&str] = &[
    "awful",
    "bad",
    "boring",
    "broken",
    "chaotic",
    "confusing",
    "cramped",
    "crowded",
    "dirty",
    "disappointed",
    "disappointing",
    "disorganized",
    "disorganised",
    "expensive",
    "horrible",
    "late",
    "long",
    "noisy",
    "overpriced",
    "poor",
    "rude",
    "scam",
    "slow",
    "terrible",
    "unhelpful",
    "unpleasant",
    "unsafe",
    "waste",
    "worst",
];

const NEGATIONS: &[&str] = &[
    "not", "no", "never", "none", "nothing", "neither", "nor", "hardly", "barely", "dont",
    "doesnt", "didnt", "isnt", "wasnt", "arent", "werent", "wont", "cant", "cannot", "couldnt",
    "shouldnt", "wouldnt",
];

const TOXIC_TERMS: &[&str] = &[
    "abuse",
    "asshole",
    "bastard",
    "bitch",
    "cunt",
    "die",
    "dumb",
    "disgusting",
    "fuck",
    "fucking",
    "garbage",
    "hate",
    "idiot",
    "idiots",
    "kill",
    "loser",
    "moron",
    "racist",
    "scum",
    "sexist",
    "shit",
    "stupid",
    "trash",
    "worthless",
];

const TOXIC_PHRASES: &[&str] = &[
    "shut up",
    "kill yourself",
    "go die",
    "fuck off",
    "piece of shit",
    "you suck",
];

const PRAISE_THEMES: &[(&str, &[&str])] = &[
    (
        "friendly staff and service",
        &[
            "staff",
            "friendly",
            "helpful",
            "service",
            "welcoming",
            "polite",
        ],
    ),
    (
        "smooth organization and entry",
        &[
            "organized",
            "organised",
            "smooth",
            "entry",
            "queue",
            "checkin",
            "seamless",
            "efficient",
        ],
    ),
    (
        "great music and performances",
        &[
            "music",
            "lineup",
            "band",
            "dj",
            "performance",
            "performances",
            "artist",
            "sound",
        ],
    ),
    (
        "good food and drinks",
        &[
            "food",
            "drink",
            "drinks",
            "bar",
            "cocktail",
            "cocktails",
            "snack",
            "snacks",
        ],
    ),
    (
        "vibrant atmosphere",
        &[
            "atmosphere",
            "vibe",
            "vibes",
            "energy",
            "crowd",
            "ambience",
            "venue",
            "decor",
        ],
    ),
    (
        "good value for money",
        &["value", "worth", "affordable", "pricing", "price", "cheap"],
    ),
    (
        "clean and safe venue",
        &["clean", "safe", "security", "comfortable", "spacious"],
    ),
];

const COMPLAINT_THEMES: &[(&str, &[&str])] = &[
    (
        "crowding and long queues",
        &[
            "crowded", "crowd", "packed", "queue", "queues", "wait", "waiting", "lines",
        ],
    ),
    (
        "high prices",
        &[
            "expensive",
            "overpriced",
            "pricey",
            "cost",
            "prices",
            "price",
            "costly",
        ],
    ),
    (
        "audio and sound issues",
        &["audio", "sound", "volume", "muffled", "noisy"],
    ),
    (
        "poor organization and delays",
        &[
            "disorganized",
            "disorganised",
            "delayed",
            "delay",
            "delays",
            "late",
            "started",
            "cancelled",
            "canceled",
            "confusing",
            "chaotic",
        ],
    ),
    (
        "food and drink quality",
        &[
            "food", "drink", "drinks", "bar", "warm", "water", "snack", "snacks",
        ],
    ),
    (
        "staff and security concerns",
        &[
            "rude",
            "unhelpful",
            "security",
            "staff",
            "bouncer",
            "aggressive",
        ],
    ),
    (
        "venue facilities",
        &[
            "dirty",
            "restroom",
            "restrooms",
            "toilet",
            "toilets",
            "facility",
            "facilities",
            "seating",
            "hot",
            "cramped",
        ],
    ),
    (
        "ticketing and entry problems",
        &[
            "ticket", "tickets", "entry", "scan", "scanner", "app", "refund", "line",
        ],
    ),
];

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|part| part.trim_matches('\''))
        .filter(|part| !part.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn is_negated(tokens: &[String], index: usize) -> bool {
    if index > 0 && NEGATIONS.contains(&tokens[index - 1].as_str()) {
        return true;
    }
    index > 1 && NEGATIONS.contains(&tokens[index - 2].as_str())
}

fn count_toxic_terms(text: &str, tokens: &[String]) -> u32 {
    let lower = text.to_lowercase();
    let mut count = 0u32;
    for token in tokens {
        if TOXIC_TERMS.contains(&token.as_str()) {
            count += 1;
        }
    }
    for phrase in TOXIC_PHRASES {
        if lower.contains(phrase) {
            count += 1;
        }
    }
    count
}

fn theme_matches(tokens: &[String], needles: &[&str]) -> bool {
    tokens.iter().any(|token| {
        needles
            .iter()
            .any(|needle| token == needle || token.starts_with(needle))
    })
}

fn top_themes(themes: &[(&str, &[&str])], counts: &HashMap<usize, u32>) -> Vec<String> {
    let mut ranked: Vec<(usize, u32)> = counts
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(index, count)| (*index, *count))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked
        .into_iter()
        .take(3)
        .map(|(index, _)| themes[index].0.to_string())
        .collect()
}

pub fn analyze_review_sentiment(review_text: &str) -> SentimentAnalysis {
    let tokens = tokenize(review_text);
    let mut positive_matches = 0u32;
    let mut negative_matches = 0u32;

    for (index, token) in tokens.iter().enumerate() {
        let negated = is_negated(&tokens, index);
        let positive = POSITIVE_TERMS.contains(&token.as_str());
        let negative = NEGATIVE_TERMS.contains(&token.as_str());

        if positive && !negative {
            if negated {
                negative_matches += 1;
            } else {
                positive_matches += 1;
            }
        } else if negative && !positive {
            if negated {
                positive_matches += 1;
            } else {
                negative_matches += 1;
            }
        }
    }

    let toxic_terms = count_toxic_terms(review_text, &tokens);
    let raw = (positive_matches as i32 - (negative_matches + toxic_terms) as i32) * 20;
    let score = raw.clamp(-100, 100);
    let polarity = if score > 0 {
        SentimentPolarity::Positive
    } else if score < 0 {
        SentimentPolarity::Negative
    } else {
        SentimentPolarity::Neutral
    };

    SentimentAnalysis {
        polarity,
        score,
        positive_matches,
        negative_matches,
        toxic_terms,
        is_toxic: toxic_terms > 0,
    }
}

pub fn flag_toxic_review(review_text: &str) -> bool {
    let tokens = tokenize(review_text);
    count_toxic_terms(review_text, &tokens) > 0
}

pub fn generate_sentiment_summary(event_id: &str, reviews: &[EventReview]) -> SentimentSummary {
    let relevant: Vec<&EventReview> = reviews
        .iter()
        .filter(|review| review.event_id == event_id)
        .collect();

    let mut positive_count = 0u32;
    let mut neutral_count = 0u32;
    let mut negative_count = 0u32;
    let mut toxic_count = 0u32;
    let mut score_total = 0i32;
    let mut praise_counts: HashMap<usize, u32> = HashMap::new();
    let mut complaint_counts: HashMap<usize, u32> = HashMap::new();

    for review in &relevant {
        let analysis = analyze_review_sentiment(&review.text);
        score_total += analysis.score;
        if analysis.is_toxic {
            toxic_count += 1;
        }
        match analysis.polarity {
            SentimentPolarity::Positive => positive_count += 1,
            SentimentPolarity::Neutral => neutral_count += 1,
            SentimentPolarity::Negative => negative_count += 1,
        }

        let tokens = tokenize(&review.text);
        if analysis.polarity == SentimentPolarity::Positive {
            for (index, (_, needles)) in PRAISE_THEMES.iter().enumerate() {
                if theme_matches(&tokens, needles) {
                    *praise_counts.entry(index).or_insert(0) += 1;
                }
            }
        }
        if analysis.polarity == SentimentPolarity::Negative {
            for (index, (_, needles)) in COMPLAINT_THEMES.iter().enumerate() {
                if theme_matches(&tokens, needles) {
                    *complaint_counts.entry(index).or_insert(0) += 1;
                }
            }
        }
    }

    let review_count = relevant.len() as u32;
    let average_score = if review_count == 0 {
        0
    } else {
        score_total / review_count as i32
    };
    let common_praise = top_themes(PRAISE_THEMES, &praise_counts);
    let common_complaints = top_themes(COMPLAINT_THEMES, &complaint_counts);

    let summary = if review_count == 0 {
        format!("No reviews available for event {event_id}.")
    } else {
        let positive_pct = positive_count * 100 / review_count;
        let neutral_pct = neutral_count * 100 / review_count;
        let negative_pct = negative_count * 100 / review_count;
        let praise_text = if common_praise.is_empty() {
            "none".to_string()
        } else {
            common_praise.join(", ")
        };
        let complaint_text = if common_complaints.is_empty() {
            "none".to_string()
        } else {
            common_complaints.join(", ")
        };
        let toxic_note = if toxic_count > 0 {
            format!(" {toxic_count} review(s) flagged as toxic.")
        } else {
            String::new()
        };
        format!(
            "{review_count} review(s): {positive_pct}% positive, {neutral_pct}% neutral, {negative_pct}% negative. Common praise: {praise_text}. Common complaints: {complaint_text}.{toxic_note}"
        )
    };

    SentimentSummary {
        event_id: event_id.to_string(),
        review_count,
        average_score,
        positive_count,
        neutral_count,
        negative_count,
        toxic_count,
        common_praise,
        common_complaints,
        summary,
    }
}

impl EventReviewStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn submit_review(
        &mut self,
        event_id: &str,
        attendee_id: &str,
        rating: Option<u8>,
        text: &str,
        now_unix: u64,
    ) -> Result<EventReview, String> {
        if event_id.trim().is_empty() || attendee_id.trim().is_empty() {
            return Err("event_id and attendee_id are required".to_string());
        }
        if text.trim().is_empty() {
            return Err("review text is required".to_string());
        }
        if let Some(value) = rating {
            if !(1..=5).contains(&value) {
                return Err("rating must be between 1 and 5".to_string());
            }
        }

        let review_id = format!("review-{}-{}", event_id.trim(), self.reviews.len() + 1);
        let review = EventReview {
            review_id,
            event_id: event_id.trim().to_string(),
            attendee_id: attendee_id.trim().to_string(),
            rating,
            text: text.trim().to_string(),
            submitted_at_unix: now_unix,
        };
        self.reviews.push(review.clone());
        Ok(review)
    }

    pub fn reviews(&self) -> &[EventReview] {
        &self.reviews
    }

    pub fn reviews_for_event(&self, event_id: &str) -> Vec<EventReview> {
        self.reviews
            .iter()
            .filter(|review| review.event_id == event_id)
            .cloned()
            .collect()
    }

    pub fn generate_sentiment_summary(&self, event_id: &str) -> SentimentSummary {
        generate_sentiment_summary(event_id, &self.reviews)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_positive_negative_and_negated_reviews() {
        let positive = analyze_review_sentiment(
            "Amazing event with friendly staff and a great atmosphere, loved it",
        );
        assert_eq!(positive.polarity, SentimentPolarity::Positive);
        assert!(positive.score > 0);
        assert!(!positive.is_toxic);

        let negative = analyze_review_sentiment(
            "Terrible experience: overpriced drinks, crowded and rude staff",
        );
        assert_eq!(negative.polarity, SentimentPolarity::Negative);
        assert!(negative.score < 0);

        let negated =
            analyze_review_sentiment("The event was not good and the entry was not smooth");
        assert_eq!(negated.polarity, SentimentPolarity::Negative);
        assert!(negated.negative_matches >= 2);
    }

    #[test]
    fn flags_toxic_reviews() {
        assert!(flag_toxic_review("You are an idiot, shut up"));
        assert!(flag_toxic_review("This is absolute garbage and worthless"));
        assert!(!flag_toxic_review("Great event, friendly staff"));
    }

    #[test]
    fn generates_aggregate_summary_with_themes() {
        let mut store = EventReviewStore::new();
        store
            .submit_review(
                "evt-1",
                "alice",
                Some(5),
                "Amazing atmosphere and friendly staff, smooth entry and great music",
                1_000,
            )
            .unwrap();
        store
            .submit_review(
                "evt-1",
                "bob",
                Some(2),
                "Overpriced drinks, crowded venue with long queues and rude staff",
                1_100,
            )
            .unwrap();
        store
            .submit_review(
                "evt-1",
                "carol",
                Some(1),
                "You are an idiot and this was trash",
                1_200,
            )
            .unwrap();
        store
            .submit_review("evt-2", "dave", Some(4), "Good event overall", 1_300)
            .unwrap();

        let summary = store.generate_sentiment_summary("evt-1");
        assert_eq!(summary.review_count, 3);
        assert_eq!(summary.positive_count, 1);
        assert_eq!(summary.negative_count, 2);
        assert_eq!(summary.toxic_count, 1);
        assert!(summary
            .common_praise
            .iter()
            .any(|theme| theme.contains("staff")));
        assert!(summary
            .common_complaints
            .iter()
            .any(|theme| theme.contains("crowding") || theme.contains("prices")));
        assert!(summary.summary.contains("3 review(s)"));
        assert!(summary.summary.contains("toxic"));

        let empty = generate_sentiment_summary("missing", store.reviews());
        assert_eq!(empty.review_count, 0);
        assert_eq!(empty.average_score, 0);
    }
}
