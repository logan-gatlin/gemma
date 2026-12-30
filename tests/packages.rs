use crate::common::shipped;
use crate::fixture::Fixture;
use gemma::{Engine, Form, Graph, Project, Sheet, States};
use gemma_shared::Real as _;
use gemma_shared::system;
use serde_json::{Value, json};
use std::{fs, path::Path};

const STOPPED: &str = "process.exit(17); export default class { static test = ''; }";

fn put(dir: &Path, file: &str, text: impl ToString) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text.to_string()).unwrap();
}

fn open(dir: &Path) -> Engine {
    Engine::in_project(dir, include_str!("../src/prelude.ts"), None).unwrap()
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
    let root = folder.path().real().unwrap();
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
            import { get } from "../shared";
            export default class { static meta = { name:"Custom shade" }; execute(): { value: number }[] { return [{ value:get() }]; } };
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
            json!({"name":"tool","main":"main.cjs","types":"main.d.cts","gemma":{"nodes":{"hidden":"./hidden.js"}}}),
        );
        put(
            &dir,
            "node_modules/tool/main.d.cts",
            "export const value: number;",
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
    let data = graph(json!({"nodes":{"a":{"kind":"old#shade"},"b":{"kind":"new#shade"}}}));
    let values = engine.compile(&data).unwrap().run().unwrap();
    assert_eq!(values["a"]["value"][0], 1);
    assert_eq!(values["b"]["value"][0], 2);
}

#[test]
fn a_package_names_and_describes_its_shelf_or_falls_back_to_what_it_has() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
    let cases = [
        (
            json!({"description":"Palettes for print","gemma":{"name":"Colors"}}),
            ("Colors", "Palettes for print"),
        ),
        (json!({"gemma":{"name":"Colors"}}), ("Colors", "")),
        (json!({"description":"For npm"}), ("case-2", "For npm")),
        (json!({}), ("case-3", "")),
        (
            json!({"description":" For\n npm","gemma":{"name":"  Lower\n thirds "}}),
            ("Lower thirds", "For npm"),
        ),
        (
            json!({"description":["no"],"gemma":{"name":7}}),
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
        json!({"gemma":{"name":"Mine"},"dependencies":dependencies}),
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
    let root = folder.path().real().unwrap();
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
      import {value} from "../modules/value.ts";
      import upper from "../modules/upper.cjs";
      const message: string = upper(value);
      export default class { execute(): { message: string }[] { return [{message}]; } };
    "#,
    );
    let project = Project::open(&root).unwrap();
    assert_eq!(own(&project), 1);
    assert_eq!(project.modules.len(), 2);
    let mut engine = open(&root);
    project.register(&mut engine, "message").unwrap();
    let mut graph = engine
        .compile(&graph(json!({"nodes":{"greeting":{"kind":"message"}}})))
        .unwrap();
    assert_eq!(graph.run().unwrap()["greeting"]["message"][0], "HI");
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
    engine.fixture("probe", r#"
      if ([typeof source, typeof detector, typeof weightedInputs, typeof Deno].some(type=>type !== "undefined")) throw Error("Leaked helper");
      if (global !== globalThis) throw Error("Shadowed Node global");
      export default class { static test = ''; };
    "#).unwrap();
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
                if data["dependencies"][name].is_string()
                    || data["optionalDependencies"][name].is_string()
                {
                    let installed = package.dir.join("node_modules").join(name);
                    let link = into.join("node_modules").join(name);
                    fs::create_dir_all(link.parent().unwrap()).unwrap();
                    system::link(installed.real().unwrap(), link).unwrap();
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
        let root = folder.path().real().unwrap();
        let project = install(&root, name);
        assert!(project.missing.is_empty());
        assert_eq!(project.nodes.len(), package.nodes.len());
        let mut engine = open(&root);
        for (key, path) in &project.nodes {
            let source = fs::read_to_string(path).unwrap();
            let signature = gemma::signatures::shipped(&shipped.nodes[key]).unwrap();
            engine
                .register_signed_at(key, &source, Some(path), signature)
                .unwrap();
        }
    }
}

#[test]
fn other_packages_can_import_the_camera_and_surface_apis() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
    put(
        &root,
        "nodes/probe.ts",
        r#"import { cameras, project, unproject } from "@gemma/scene";
           import { createSurface, gridColumns, Surface, surfacePoints } from "@gemma/scene/surface.ts";
           export default class {
               execute(): { found: boolean }[] { return [{
                   found: [cameras.from, project, unproject, createSurface, gridColumns, Surface, surfacePoints].every(api => api !== undefined),
               }]; }
           };"#,
    );
    let project = install(&root, "@gemma/scene");
    let mut engine = open(&root);
    project.register(&mut engine, "probe").unwrap();
    let empty = Default::default();
    let values = engine.execute("probe", &empty, &empty).unwrap();
    assert_eq!(values["found"][0], true);
}

#[test]
fn a_node_of_a_project_uses_the_layouts_of_the_scene_library() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
    put(
        &root,
        "nodes/names.ts",
        r#"
        import type { Fields, Points } from "@gemma/core";
        import { arrange, fields } from "@gemma/scene/layouts.ts";
        const ring = { layout: "Ring", count: 4, radius: 2, rotation: 90, position: [0, 0, 0], plane: "Wall", turn: "Follow" } as const;
        export default class {
            execute(rows: readonly { elements: Points<Fields<typeof fields>> | null }[]): { names: string[] | null, first: number[] | null }[] { return rows.map(({ elements }) => ({
                names: elements && [...elements.id],
                first: Array.from(arrange(ring)?.position.slice(0, 3) ?? []),
            })); }
        };"#,
    );
    let project = install(&root, "@gemma/scene");
    let mut engine = open(&root);
    for key in ["@gemma/scene#distribute", "names"] {
        project.register(&mut engine, key).unwrap();
    }
    let data = graph(json!({"nodes":{
        "grid":{"kind":"@gemma/scene#distribute","values":{"count":2,"rows":2}},
        "names":{"kind":"names","inputs":{"elements":"grid.places"}}
    }}));
    let values = engine.compile(&data).unwrap().run().unwrap();
    assert_eq!(
        values["names"]["names"][0],
        json!(["0,0", "1,0", "0,1", "1,1"])
    );
    assert_eq!(values["names"]["first"][0], json!([0, 2, 0]));
}

#[test]
fn a_mistake_in_one_file_leaves_out_only_what_it_concerns() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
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
        files
            .map(|file| file.replace('\\', "/"))
            .collect::<Vec<_>>()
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
    let wrong = Path::new("nodes").join("a#b.js");
    let missing = format!("Missing node good#a. {}: ", wrong.display());
    assert!(error.to_string().contains(&missing));
}

#[test]
fn unexpected_bun_exit_preserves_the_registered_graph_on_restart() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
    put(
        &root,
        "modules/scale.ts",
        "export const twice = (n: number) => n * 2;",
    );
    put(
        &root,
        "nodes/demo.ts",
        r#"
        import {twice} from "../modules/scale.ts";
        export default class { n = 0; execute(rows: readonly { n: number | null }[]): { result: number | null }[] { return rows.map(({ n }) => ({result: n === null ? null : twice(n)})); } };
    "#,
    );
    let project = Project::open(&root).unwrap();
    let graph = graph(json!({"nodes":{"example":{"kind":"demo","values":{"n":21}}}}));
    let mut live = project.engine(&graph).unwrap().live(&graph).unwrap();
    let ids = ["example".into()];
    live.refresh_at(&ids, std::time::Duration::ZERO).unwrap();
    assert_eq!(live.results()["example"]["result"][0], 42);
    let error = live.fixture("stopped", STOPPED).unwrap_err();
    assert!(error.to_string().contains("crashed"), "{error}");
    assert!(live.metadata("stopped").is_none());
    live.refresh_at(&ids, std::time::Duration::from_secs(1))
        .unwrap();
    assert_eq!(live.results()["example"]["result"][0], 42);
}

#[test]
fn a_project_opened_later_never_takes_the_core_from_the_link_beside_it_or_a_copy_of_its_own() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().real().unwrap();
    let [start, project] = ["start", "home/Projects/one"].map(|name| root.join(name));
    for made in [&start, &project, &root.join("home/node_modules")] {
        fs::create_dir_all(made).unwrap();
    }
    put(
        &root,
        "old/core/package.json",
        r#"{"exports":"./index.ts"}"#,
    );
    put(&root, "old/core/index.ts", "throw Error('Taken');");
    system::link_folder(root.join("old"), root.join("home/node_modules/@gemma")).unwrap();
    let mut live = open(&start).live(&graph(json!({"nodes":{}}))).unwrap();
    live.move_to(&start, &project, false).unwrap();
    live.fixture("stopped", STOPPED).unwrap_err();
    for file in ["package.json", "index.ts"] {
        let text = fs::read_to_string(root.join("old/core").join(file)).unwrap();
        put(&project, &format!("node_modules/@gemma/core/{file}"), text);
    }
    let own = "throw Error('Taken');";
    put(&project, "node_modules/@gemma/core/internal.ts", own);
    let node = "import { all } from '@gemma/core';
        import { equalValues } from '@gemma/core/internal.ts';
        export default class { static test = 'out n:number'; execute() { return [{ n: all && equalValues(1, 1) ? 1 : 0 }]; } };";
    live.fixture("demo", node).unwrap();
}

#[test]
fn packages_are_restored_only_when_they_changed() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let root = folder.path().real().unwrap();
    put(
        &root,
        "package.json",
        json!({"name": "all", "workspaces": ["one"], "dependencies": {"one": "workspace:*"}}),
    );
    put(&root, "one/package.json", json!({"name": "one"}));
    let mut install = gemma::bun_command();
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
        system::unlink_folder(&link).unwrap();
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
        let inputs = interface.inputs.keys().chain(interface.groups.keys());
        let declared = inputs.filter(|port| !interface.stray.contains(*port));
        let inputs = declared.map(|port| (true, port));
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
    for key in project.nodes.keys() {
        project.register(&mut engine, key).unwrap();
    }
    for (name, package) in &project.packages {
        let shots = fs::read_to_string(package.dir.join("shots.json"))
            .map(|text| States::read(&text).unwrap())
            .unwrap_or_default();
        for id in package.nodes.keys() {
            let kind = format!("{name}#{id}");
            read(
                &kind,
                &engine.resolve(&kind, &gemma::Values::new()).unwrap(),
            );
            let states = shots.get(id).into_iter();
            let states = states.flat_map(|states| states.all.values());
            for state in states.filter(|state| state.error.is_none()) {
                let mut node = gemma::Node::new(id, &kind);
                node.args = state.args.clone().unwrap_or_default();
                node.config = state.values.clone().unwrap_or_default();
                let mut graph = Graph::default();
                graph.nodes.push(node);
                if let Ok(interfaces) = engine.check(&graph) {
                    read(&kind, &interfaces[id]);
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
                let setup = fs::read_to_string(variant.join("setup.json")).unwrap();
                let mut graph = Sheet::read(&setup, Form::Setup).unwrap().graph;
                graph.belong(name);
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
fn every_cable_of_a_shipped_setup_ends_at_a_port() {
    let project = shipped();
    let mut engine = open(&project.root);
    for key in project.nodes.keys() {
        project.register(&mut engine, key).unwrap();
    }
    let inside = |path: &Path| {
        let entries = fs::read_dir(path).into_iter().flatten();
        entries
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>()
    };
    let mut wrong = Vec::new();
    for (name, package) in &project.packages {
        let mut folders = inside(&package.dir.join("groups"));
        for node in inside(&package.dir.join("variants")) {
            folders.extend(inside(&node));
        }
        for folder in folders {
            let setup = fs::read_to_string(folder.join("setup.json")).unwrap();
            let mut graph = Sheet::read(&setup, Form::Setup).unwrap().graph;
            graph.belong(name);
            for (id, interface) in engine.check(&graph).unwrap() {
                let stray = interface.stray.iter();
                wrong.extend(stray.map(|port| format!("{}: {id}.{port}", folder.display())));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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

#[test]
fn every_demo_has_its_picture_and_every_picture_its_node() {
    let project = shipped();
    let mut wrong = vec![];
    for (name, package) in &project.packages {
        let files: Vec<_> = fs::read_dir(package.dir.join("demos"))
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().path())
            .collect();
        let stem =
            |path: &std::path::PathBuf| path.file_stem().unwrap().to_str().unwrap().to_owned();
        let of = |kind: &str| {
            let found = files
                .iter()
                .filter(|path| path.extension().unwrap() == kind);
            found.map(stem).collect::<std::collections::BTreeSet<_>>()
        };
        let demos = files
            .iter()
            .filter(|path| path.extension().unwrap() == "json");
        let demos: String = demos
            .map(|path| fs::read_to_string(path).unwrap())
            .collect();
        let (told, pictures) = (of("json"), of("webp"));
        let bare = told.difference(&pictures);
        wrong.extend(bare.map(|node| format!("{name} {node}: demos/{node}.webp is missing")));
        for (kind, names) in [("json", &told), ("webp", &pictures), ("webm", &of("webm"))] {
            let astray = names.iter().filter(|node| {
                !package.nodes.contains_key(*node)
                    && !demos.contains(&format!("demos/{node}.{kind}"))
            });
            wrong.extend(astray.map(|node| format!("{name} has no node for demos/{node}.{kind}")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
