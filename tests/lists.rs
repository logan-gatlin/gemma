use crate::common::{graph, library_node};
use crate::fixture::Fixture;
use gemma::{Engine, Values};
use serde_json::{Value, json};

async fn node(kind: &str) -> impl FnMut(Value, Value) -> Values {
    let mut engine = Engine::new().unwrap();
    engine.register("node", library_node(kind)).await.unwrap();
    let values = |data| serde_json::from_value(data).unwrap();
    move |config, inputs| {
        engine
            .execute("node", &values(config), &values(inputs))
            .unwrap()
    }
}

#[tokio::test]
async fn a_number_series_hits_the_middle_and_keeps_whole_steps() {
    let mut series = node("number-series").await;
    let small = series(json!({}), json!({"from":0.1,"to":3.9,"count":7}));
    assert_eq!(small["numbers"][3], 2);
    let wide = series(
        json!({}),
        json!({"from":0,"to":18032430941577_i64,"count":1000}),
    );
    assert_eq!(wide["numbers"][501], 9043291192923_i64);
}

#[tokio::test]
async fn item_counts_from_zero_and_gives_nothing_beyond_the_ends() {
    let mut item = node("item").await;
    for (index, expected) in [(0., Some("a")), (1.9, Some("b")), (2., None), (-1., None)] {
        let found = item(json!({}), json!({"list":["a","b"],"index":index}));
        assert_eq!(found.get("item"), expected.map(Value::from).as_ref());
    }
    let found = item(json!({}), json!({"list":[[7,8,9],[4,5,6]],"index":1}));
    assert_eq!(found["item"], json!([4, 5, 6]));
}

#[tokio::test]
async fn sort_keeps_equal_keys_in_place_and_puts_empty_ones_last() {
    let mut sort = node("sort").await;
    let given = json!({"list":["a","b","c","d","e"],"by":[2,null,1,2,1]});
    let rising = sort(json!({}), given.clone());
    assert_eq!(rising["sorted"], json!(["c", "e", "a", "d", "b"]));
    let falling = sort(json!({"way": "Falling"}), given);
    assert_eq!(falling["order"], json!([0, 3, 2, 4, 1]));
    let found = sort(json!({}), json!({"list":["Take 10","take 2","Apple"]}));
    assert_eq!(found["order"], json!([2, 1, 0]));
}

#[tokio::test]
async fn filter_drops_what_is_empty_or_not_marked() {
    let mut filter = node("filter").await;
    let mut given = json!({"list":[1,null,3,4]});
    assert_eq!(filter(json!({}), given.clone())["kept"], json!([1, 3, 4]));
    given["keep"] = json!([true, true, null, true]);
    assert_eq!(filter(json!({}), given)["kept"], json!([1, 4]));
}

#[tokio::test]
async fn total_skips_empty_places_and_takes_vectors_apart() {
    let mut total = node("total").await;
    let sum = total(json!({"way":"Sum"}), json!({"list":[3,null,1,5]}));
    assert_eq!(sum["value"], 9);
    assert_eq!(sum["soFar"], json!([3, null, 4, 9]));
    let sum = total(json!({}), json!({"list":[1e16,1,-1e16]}));
    assert_eq!(sum["value"], 1);
    for way in ["Sum", "Mean"] {
        let result = total(
            json!({"way":way}),
            json!({"list":[1e40,1e16,1,-1e16,-1,-1e40]}),
        );
        assert_eq!(result["value"], 0);
        assert_eq!(result["soFar"][5], 0);
    }
    let mean = total(json!({"way":"Mean"}), json!({"list":[1e308,1e308]}));
    assert_eq!(mean["value"], json!(1e308));
    let mean = total(json!({"way":"Mean"}), json!({"list":[[0,4],[2,6]]}));
    assert_eq!(mean["value"], json!([1, 5]));
    let vectors = total(json!({"axis":"Vector"}), json!({"list":[[0,4],null,[2,6]]}));
    assert_eq!(vectors["value"], json!([4, null, 8]));
    assert_eq!(vectors["soFar"], json!([[0, 4], null, [2, 8]]));
}

#[tokio::test]
async fn join_lists_puts_them_end_to_end() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("join-lists", library_node("join-lists"))
        .await
        .unwrap();
    engine
        .fixture(
            "mixed",
            "export default class {
                static test = 'out first:number[][] second:number[]';
                execute() { return { first: [[1], [2, 3], [4]], second: [5] }; }
            }",
        )
        .unwrap();
    let g = graph(json!({
        "source":{"kind":"mixed"},
        "join":{"kind":"join-lists","inputs":{"list0":"source.first","list1":"source.second"}}
    }));
    let mixed = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(mixed["join"]["joined"], json!([1, 2, 3, 4, 5]));
}

#[tokio::test]
async fn text_writes_values_the_way_each_place_asks() {
    let mut text = node("text").await;
    let words = json!({"text": "{n} {n:00.0} {open} {\"n\": 1}"});
    let found = text(words, json!({"n":0.1+0.2}));
    assert_eq!(found["text"], "0.3 00.3 {open} {\"n\": 1}");
    let words = json!({"text": "{text} {n:00} {text}"});
    let found = text(words, json!({"{text}":"a", "n":1}));
    assert_eq!(found["text"], "a 01 a");
}

#[tokio::test]
async fn a_text_is_split_at_a_mark() {
    let mut split = node("split-text").await;
    let found = split(json!({"at":"Mark"}), json!({"text":"a, b,,c "}));
    assert_eq!(found["parts"], json!(["a", " b", "", "c "]));
}

#[tokio::test]
async fn filtering_survey_points_keeps_their_coordinates_and_classification() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("filter", library_node("filter"))
        .await
        .unwrap();
    engine
        .fixture(
            "survey",
            "export default class {
                static test = 'out places:points(position:vector3,classification:number) keep:boolean[]';
                execute() { return {
                    places: {length:3,position:[-500,0,0,0,0,0,500,0,0],classification:[2,5,6],survey:{center:[5123457,0,0],scale:500}},
                    keep:[true,false,true]
                }; }
            }",
        )
        .unwrap();
    engine
        .fixture(
            "measure",
            "export default class {
                static test = 'in places:points(position:vector3,classification:number); out x:number[] classes:number[]';
                execute({places}) {
                    const {center,scale}=places.survey;
                    return {x: Array.from(places.position).filter((_,i)=>i%3===0).map(x=>x/scale+center[0]),classes:Array.from(places.classification)};
                }
            }",
        )
        .unwrap();
    let g = graph(json!({
        "source":{"kind":"survey"},
        "filter":{"kind":"filter","inputs":{"list":"source.places","keep":"source.keep"}},
        "seen":{"kind":"measure","inputs":{"places":"filter.kept"}}
    }));
    let result = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(result["seen"]["x"], json!([5123456, 5123458]));
    assert_eq!(result["seen"]["classes"], json!([2, 6]));
}
