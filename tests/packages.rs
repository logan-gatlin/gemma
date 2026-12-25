use crate::common::shipped;
use gemma::{Engine, Graph, Project};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path};

fn put(dir: &Path, file: &str, text: impl ToString) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text.to_string()).unwrap();
}

fn open(dir: &Path) -> Engine {
    Engine::in_project(dir, include_str!("../src/prelude.js"), None).unwrap()
}

fn graph(data: Value) -> Graph {
    serde_json::from_value(data).unwrap()
}

fn own(project: &Project) -> usize {
    let mut names = project.nodes.keys();
    assert!(names.any(|name| name == "@gemma/scene#render"));
    let names = project.nodes.keys();
    names.filter(|name| !name.starts_with("@gemma/")).count()
}

#[test]
fn direct_packages_use_their_own_dependencies_and_stable_ids() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    put(
        &root,
        "package.json",
        json!({"dependencies":{"old":"npm:colors@1","new":"npm:colors@2","absent":"1.0.0"}}),
    );
    for (alias, version) in [("old", 1), ("new", 2)] {
        let dir = root.join("node_modules").join(alias);
        put(
            &dir,
            "package.json",
            json!({"name":"colors","version":format!("{version}.0.0"),"gemma":{"nodes":{"shade":"./src/rename-me.ts"}},"dependencies":{"tool":version.to_string()}}),
        );
        put(
            &dir,
            "src/rename-me.ts",
            r#"
            import { number } from "@gemma/core";
            import { get } from "../shared";
            export default {name:"Custom shade",outputs:{ value:number() },execute:()=>({ value:get() })};
        "#,
        );
        put(
            &dir,
            "shared.ts",
            r#"import tool from "tool"; export const get = ():number => tool.value;"#,
        );
        put(
            &dir,
            "node_modules/tool/package.json",
            json!({"name":"tool","main":"main.cjs","gemma":{"nodes":{"hidden":"./hidden.js"}}}),
        );
        put(
            &dir,
            "node_modules/tool/main.cjs",
            format!("module.exports = {{value:{version}}}"),
        );
    }
    let project = Project::open(&root).unwrap();
    assert_eq!(own(&project), 2);
    assert!(project.missing.contains("absent"));
    assert!(project.nodes.keys().all(|key| !key.ends_with("hidden")));
    let mut engine = open(&root);
    for key in project.nodes.keys() {
        project.register(&mut engine, key).unwrap();
    }
    let data =
        graph(json!({"nodes":[{"id":"a","kind":"old#shade"},{"id":"b","kind":"new#shade"}]}));
    let values = engine.compile(&data).unwrap().run().unwrap();
    assert_eq!(values["a"]["value"], 1);
    assert_eq!(values["b"]["value"], 2);
}

#[test]
fn a_package_names_and_describes_its_shelf_or_falls_back_to_what_it_has() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    let cases = [
        (
            json!({"description":"For npm","gemma":{"displayName":"Colors","description":"Palettes for print"}}),
            ("Colors", "Palettes for print"),
        ),
        (json!({"gemma":{"displayName":"Colors"}}), ("Colors", "")),
        (json!({"description":"For npm"}), ("case-2", "For npm")),
        (json!({}), ("case-3", "")),
        (
            json!({"description":"For npm","gemma":{"displayName":"  Lower\n thirds ","description":" "}}),
            ("Lower thirds", "For npm"),
        ),
        (
            json!({"description":["no"],"gemma":{"displayName":7,"description":{"en":"no"}}}),
            ("case-5", ""),
        ),
        (json!({"gemma":"no"}), ("case-6", "")),
    ];
    let mut dependencies = json!({"absent":"1.0.0"});
    for (i, (manifest, _)) in cases.iter().enumerate() {
        let key = format!("case-{i}");
        let mut manifest = manifest.clone();
        manifest["name"] = "colors".into();
        dependencies[&key] = format!("npm:colors@{i}").into();
        put(&root, &format!("node_modules/{key}/package.json"), manifest);
    }
    put(
        &root,
        "package.json",
        json!({"gemma":{"displayName":"Mine"},"dependencies":dependencies}),
    );
    let project = Project::open(&root).unwrap();
    assert!(project.packages.keys().eq(project.labels.keys()));
    for (i, (_, expected)) in cases.iter().enumerate() {
        let label = &project.labels[&format!("case-{i}")];
        assert_eq!((&*label.name, &*label.description), *expected, "{i}");
    }
}

#[test]
fn loose_nodes_import_fs_commonjs_and_shared_typescript_outside_the_picker() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    put(&root, "package.json", json!({"name":"demo","private":true}));
    put(&root, "data", "Hi");
    put(
        &root,
        "modules/value.ts",
        r#"import {readFileSync} from "node:fs"; export const value: string = readFileSync("data","utf8");"#,
    );
    put(
        &root,
        "modules/upper.cjs",
        "module.exports = s => s.toUpperCase();",
    );
    put(
        &root,
        "nodes/message.ts",
        r#"
      import {string} from "@gemma/core";
      import {value} from "../modules/value.ts";
      import upper from "../modules/upper.cjs";
      const message: string = upper(value);
      export default {outputs: {message:string()},execute:()=>({message})};
    "#,
    );
    let project = Project::open(&root).unwrap();
    assert_eq!(own(&project), 1);
    assert_eq!(project.modules.len(), 2);
    let mut engine = open(&root);
    project.register(&mut engine, "message").unwrap();
    let mut graph = engine
        .compile(&graph(
            json!({"nodes":[{"kind":"message","id":"greeting"}]}),
        ))
        .unwrap();
    assert_eq!(graph.run().unwrap()["greeting"]["message"], "HI");
}

#[test]
fn a_shipped_library_can_be_added_without_the_others() {
    let shipped = shipped();
    assert!(shipped.packages.contains_key("@gemma/core"));
    for (name, package) in &shipped.packages {
        let manifest = fs::read_to_string(package.dir.join("package.json")).unwrap();
        let manifest: Value = serde_json::from_str(&manifest).unwrap();
        for other in shipped.packages.keys() {
            let peer = manifest["peerDependencies"][other].is_string();
            let optional = manifest["peerDependenciesMeta"][other]["optional"] == true;
            assert!(
                manifest["dependencies"][other].is_null() && peer == optional,
                "{name} needs {other}"
            );
        }
    }
}

#[test]
fn shipped_nodes_import_their_helpers_and_do_not_inject_them() {
    let project = shipped();
    assert!(!project.nodes.contains_key("detector"));
    let mut engine = open(&project.root);
    for key in project.nodes.keys() {
        project.register(&mut engine, key).unwrap();
    }
    engine.register_at("probe", r#"
      if ([typeof source, typeof detector, typeof weightedInputs, typeof Deno].some(type=>type !== "undefined")) throw Error("Leaked helper");
      if (global !== globalThis) throw Error("Shadowed Node global");
      export default {};
    "#,None).unwrap();
}

fn install(root: &Path, name: &str) -> Project {
    fn copy(shipped: &Project, name: &str, into: &Path) {
        let package = &shipped.packages[name];
        let manifest = package.dir.join("package.json");
        let modules = package.nodes.values().chain(&package.modules);
        for path in modules.chain([&manifest]) {
            let file = path.strip_prefix(&package.dir).unwrap();
            let text = fs::read_to_string(path).unwrap();
            put(into, file.to_str().unwrap(), text);
        }
        let others = package.dependencies.keys();
        for name in others.filter(|name| *name != "@gemma/core") {
            if !shipped.packages.contains_key(name) {
                let data: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
                if data["dependencies"][name].is_string() {
                    let installed = package.dir.join("node_modules").join(name);
                    let link = into.join("node_modules").join(name);
                    fs::create_dir_all(link.parent().unwrap()).unwrap();
                    symlink(installed.canonicalize().unwrap(), link).unwrap();
                }
                continue;
            }
            copy(shipped, name, &into.join("node_modules").join(name));
        }
    }
    let shipped = shipped();
    copy(shipped, name, &root.join("node_modules").join(name));
    put(
        root,
        "package.json",
        json!({"dependencies":{name:shipped.packages[name].version}}),
    );
    Project::open(root).unwrap()
}

#[test]
fn every_shipped_package_works_with_nothing_but_its_dependencies() {
    let import = regex::Regex::new(r#"(?m)(?:\bfrom|^import) "([^"]+)";?$"#).unwrap();
    let shipped = shipped();
    for (name, package) in &shipped.packages {
        for path in package.nodes.values().chain(&package.modules) {
            for found in import.captures_iter(&fs::read_to_string(path).unwrap()) {
                let from = &found[1];
                let known = from.starts_with("./")
                    || from.starts_with("node:")
                    || package.dependencies.keys().any(|name| {
                        let file = from.strip_prefix(name.as_str());
                        file.is_some_and(|file| file.is_empty() || file.starts_with('/'))
                    });
                assert!(known, "{} imports {from}", path.display());
            }
        }
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        let project = install(&root, name);
        assert!(project.missing.is_empty());
        assert_eq!(project.nodes.len(), package.nodes.len());
        let mut engine = open(&root);
        for key in project.nodes.keys() {
            project.register(&mut engine, key).unwrap();
        }
    }
}

#[test]
fn other_packages_can_import_the_camera_and_surface_apis() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    put(
        &root,
        "nodes/probe.js",
        r#"import { cameraShape, project, unproject } from "@gemma/scene";
           import { createSurface, gridColumns, Surface, surfacePoints } from "@gemma/scene/surface.js";
           export default {
               outputs: { found: boolean() },
               execute: () => ({
                   found: ![cameraShape, project, unproject, createSurface, gridColumns, Surface, surfacePoints].includes(undefined),
               }),
           };"#,
    );
    let project = install(&root, "@gemma/scene");
    let mut engine = open(&root);
    project.register(&mut engine, "probe").unwrap();
    let empty = Default::default();
    let values = engine.execute("probe", &empty, &empty).unwrap();
    assert_eq!(values["found"], true);
}

#[test]
fn a_node_of_a_project_uses_the_layouts_of_the_scene_library() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    put(
        &root,
        "nodes/names.js",
        r#"
        import { array, number, string } from "@gemma/core";
        import { arrange, element } from "@gemma/scene/layouts.js";
        import { vectorsOf } from "@gemma/scene/places.js";
        const ring = { layout: "Ring", count: 4, radius: 2, rotation: 90, position: [0, 0, 0], plane: "Wall", turn: "Follow" };
        export default {
            inputs: { elements: array(element) },
            outputs: { names: array(string()), first: array(number()), fault: string() },
            execute: ({ inputs }) => ({
                names: inputs.elements.map(({ id }) => id),
                first: vectorsOf(arrange(ring).places, "position")[0],
                fault: arrange({ ...ring, count: 2e6 }).fault,
            }),
        };"#,
    );
    let project = install(&root, "@gemma/scene");
    let mut engine = open(&root);
    for key in ["@gemma/scene#distribute", "names"] {
        project.register(&mut engine, key).unwrap();
    }
    let data = graph(json!({
        "nodes":[{"id":"grid","kind":"@gemma/scene#distribute","config":{"count":2,"rows":2}},{"id":"names","kind":"names"}],
        "connections":[{"from":{"node":"grid","port":"places"},"to":{"node":"names","port":"elements"}}]
    }));
    let values = engine.compile(&data).unwrap().run().unwrap();
    assert_eq!(
        values["names"]["names"],
        json!(["0,0", "1,0", "0,1", "1,1"])
    );
    assert_eq!(values["names"]["first"], json!([0, 2, 0]));
    assert_eq!(values["names"]["fault"], "At most 1,000,000");
}

#[test]
fn a_mistake_in_one_file_leaves_out_only_what_it_concerns() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    let good = json!({"name":"good","gemma":{"nodes":{
        "a":"./a.js", "up":"../../nodes/own.js", "far":"/absolute.js", "text":"a.txt", "x#y":"./a.js"
    }}});
    let manifest = json!({
        "workspaces":["packages/*"],
        "dependencies":{"good":"workspace:*", "bad":"workspace:*", "..":"1.0.0"}
    });
    put(&root, "package.json", &manifest);
    put(&root, "packages/good/package.json", good);
    put(&root, "packages/bad/package.json", "{");
    for file in [
        "packages/good/a.js",
        "nodes/own.js",
        "nodes/own.ts",
        "nodes/a#b.js",
    ] {
        put(&root, file, "");
    }
    let names = |project: &Project| {
        let names = project.nodes.keys().cloned();
        let names = names.filter(|name| !name.starts_with("@gemma/"));
        names.collect::<Vec<_>>()
    };
    let wrong = |project: &Project| {
        let files = project.problems.keys();
        let files = files.map(|file| file.strip_prefix(&root).unwrap().to_str().unwrap());
        files.map(str::to_owned).collect::<Vec<_>>()
    };
    let project = Project::open(&root).unwrap();
    assert_eq!(names(&project), ["good#a", "own"]);
    assert_eq!(project.nodes["own"], root.join("nodes/own.ts"));
    assert!(project.missing.contains("bad"));
    let mut expected = vec![
        "nodes/a#b.js",
        "package.json",
        "packages/bad/package.json",
        "packages/good/package.json",
    ];
    assert_eq!(wrong(&project), expected);

    put(&root, "package.json", "{");
    let used = &mut Default::default();
    let same = Project::open_tracked(&root, None, false, Some(&project), used).unwrap();
    assert_eq!(names(&same), ["good#a", "own"]);
    assert_eq!(wrong(&same), expected);
    expected.truncate(2);
    let fresh = Project::open(&root).unwrap();
    assert_eq!(names(&fresh), ["own"]);
    assert_eq!(wrong(&fresh), expected);
    let error = fresh.register(&mut open(&root), "good#a").unwrap_err();
    let missing = "Missing node good#a. nodes/a#b.js: ";
    assert!(error.to_string().contains(missing));
}

#[test]
fn unexpected_bun_exit_preserves_the_registered_graph_on_restart() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    put(
        &root,
        "modules/scale.ts",
        "export const twice = (n: number) => n * 2;",
    );
    put(
        &root,
        "nodes/demo.ts",
        r#"
        import {number} from "@gemma/core";
        import {twice} from "../modules/scale.ts";
        export default {config:{n:0},outputs:{result:number()},execute:({config})=>({result:twice(config.n)})};
    "#,
    );
    let project = Project::open(&root).unwrap();
    let graph = graph(json!({"nodes":[{"id":"example","kind":"demo","config":{"n":21}}]}));
    let mut live = project.engine(&graph).unwrap().live(&graph).unwrap();
    let ids = ["example".into()];
    live.refresh_at(&ids, std::time::Duration::ZERO).unwrap();
    assert_eq!(live.results()["example"]["result"], 42);
    let error = live
        .register_at("stopped", "process.exit(17); export default {};", None)
        .unwrap_err();
    assert!(error.to_string().contains("crashed"), "{error}");
    assert!(live.metadata("stopped").is_none());
    live.refresh_at(&ids, std::time::Duration::from_secs(1))
        .unwrap();
    assert_eq!(live.results()["example"]["result"], 42);
}

#[test]
fn packages_are_restored_only_when_they_changed() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().canonicalize().unwrap();
    put(
        &root,
        "package.json",
        json!({"name": "all", "workspaces": ["one"], "dependencies": {"one": "workspace:*"}}),
    );
    put(&root, "one/package.json", json!({"name": "one"}));
    let mut install = gemma::bun_command().unwrap();
    let install = install.current_dir(&root).arg("install").output().unwrap();
    assert!(install.status.success());
    let link = root.join("node_modules/one");
    let lock = fs::read_to_string(root.join("bun.lock")).unwrap();
    let changed = format!("{lock}\n");
    let cases = [
        (&lock, false, true),
        (&lock, false, false),
        (&lock, true, true),
        (&changed, false, true),
    ];
    for (lock, again, runs) in cases {
        put(&root, "bun.lock", lock);
        fs::remove_file(&link).unwrap();
        let restore = if again {
            Project::reinstall
        } else {
            Project::restore
        };
        restore(&root).unwrap();
        assert_eq!(link.exists(), runs);
        if !runs {
            Project::reinstall(&root).unwrap();
        }
    }
}

#[test]
fn every_port_says_in_one_sentence_what_it_does() {
    let project = shipped();
    let mut engine = open(&project.root);
    let mut wrong = std::collections::BTreeSet::new();
    let mut read = |kind: &str, interface: &gemma::Interface| {
        let inputs = interface.inputs.keys().chain(interface.variadic.keys());
        let inputs = inputs.map(|port| (true, port));
        let outputs = interface.outputs.keys().map(|port| (false, port));
        for (input, port) in inputs.chain(outputs) {
            let words = interface.words(input, port).unwrap_or_default();
            let sentence = words.strip_suffix('.');
            if sentence.is_none_or(|words| words.contains(". ") || words.len() > 100) {
                let port = interface.owner(input, port).unwrap_or(port);
                let side = if input { "input" } else { "output" };
                wrong.insert(format!("{kind} {side} {port}: {words:?}"));
            }
        }
    };
    let json = |path: &Path| -> Value {
        fs::read_to_string(path).map_or(Value::Null, |text| serde_json::from_str(&text).unwrap())
    };
    for key in project.nodes.keys() {
        project.register(&mut engine, key).unwrap();
    }
    for (name, package) in &project.packages {
        let shots = json(&package.dir.join("shots.json"));
        for id in package.nodes.keys() {
            let kind = format!("{name}#{id}");
            read(
                &kind,
                &engine.resolve(&kind, &gemma::Values::new()).unwrap(),
            );
            let states = shots[id]
                .as_object()
                .into_iter()
                .flat_map(|states| states.values());
            for state in states.filter(|state| state["error"].is_null()) {
                let config = state["config"].as_object().cloned().unwrap_or_default();
                if let Ok(interface) = engine.resolve(&kind, &config.into_iter().collect()) {
                    read(&kind, &interface);
                }
            }
        }
        let folders = |path: &Path| {
            fs::read_dir(path)
                .into_iter()
                .flatten()
                .map(|entry| entry.unwrap().path())
        };
        for node in folders(&package.dir.join("variants")) {
            for variant in folders(&node) {
                let graph = graph(json(&variant.join("setup.json"))["workspace"]["graph"].clone());
                let interfaces = engine.check(&graph).unwrap();
                for node in &graph.nodes {
                    read(&node.kind, &interfaces[&node.id]);
                }
            }
        }
    }
    let wrong: Vec<_> = wrong.into_iter().collect();
    assert!(
        wrong.is_empty(),
        "{}\n{} ports",
        wrong.join("\n"),
        wrong.len()
    );
}

#[test]
fn every_shipped_node_stands_in_one_group_of_its_package() {
    let project = shipped();
    for (name, package) in &project.packages {
        let groups = project.labels[name].groups.iter();
        let mut grouped: Vec<_> = groups.flat_map(|(_, ids)| ids).collect();
        grouped.sort();
        let nodes: Vec<_> = package.nodes.keys().collect();
        assert_eq!(grouped, nodes, "{name}");
    }
}
