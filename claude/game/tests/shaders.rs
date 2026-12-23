use apex::render::scene_source;
use std::collections::HashSet;
use wgpu::naga::{front::wgsl, Binding, Block, BuiltIn, Expression, Function, Handle, Module, SampleLevel, Statement, TypeInner};

fn slopes(function: &Function) -> bool {
    function.expressions.iter().any(|(_, expression)| {
        matches!(expression, Expression::Derivative { .. } | Expression::ImageSample { level: SampleLevel::Auto | SampleLevel::Bias(_), .. })
    })
}

fn visit(block: &Block, looping: bool, seen: &mut dyn FnMut(&Statement, bool)) {
    for statement in block {
        seen(statement, looping);
        match statement {
            Statement::Block(inner) => visit(inner, looping, seen),
            Statement::If { accept, reject, .. } => [accept, reject].into_iter().for_each(|inner| visit(inner, looping, seen)),
            Statement::Switch { cases, .. } => cases.iter().for_each(|case| visit(&case.body, looping, seen)),
            Statement::Loop { body, continuing, .. } => [body, continuing].into_iter().for_each(|inner| visit(inner, true, seen)),
            _ => {}
        }
    }
}

fn sloped(module: &Module) -> HashSet<Handle<Function>> {
    let mut found: HashSet<_> = module.functions.iter().filter(|(_, function)| slopes(function)).map(|(handle, _)| handle).collect();
    loop {
        let before = found.len();
        for (handle, function) in module.functions.iter() {
            let mut reaches = false;
            visit(&function.body, false, &mut |statement, _| reaches |= matches!(statement, Statement::Call { function, .. } if found.contains(function)));
            if reaches {
                found.insert(handle);
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

fn faults(source: &str) -> Vec<String> {
    let module = wgsl::parse_str(source).unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    let sloped = sloped(&module);
    let name = |function: &Function| function.name.clone().unwrap_or_default();
    let mut faults = Vec::new();
    for function in module.functions.iter().map(|(_, function)| function).chain(module.entry_points.iter().map(|entry| &entry.function)) {
        visit(&function.body, false, &mut |statement, looping| {
            let found = match statement {
                Statement::Emit(range) => range.clone().any(|handle| {
                    matches!(function.expressions[handle], Expression::Derivative { .. } | Expression::ImageSample { level: SampleLevel::Auto | SampleLevel::Bias(_), .. })
                }),
                Statement::Call { function, .. } => sloped.contains(function),
                _ => false,
            };
            if looping && found {
                let called = if let Statement::Call { function, .. } = statement { name(&module.functions[*function]) } else { "a slope".into() };
                faults.push(format!("{} asks for {called} in a loop", name(function)));
            }
        });
    }
    faults
}

#[test]
fn a_slope_asked_for_in_a_loop_is_noticed() {
    let shader = "fn wide(x: f32) -> f32 { return fwidth(x); } @fragment fn f(@location(0) x: f32) -> @location(0) vec4f { var s = 0.0; for (var i = 0; i < i32(x); i++) { s += wide(x); } return vec4f(s); }";
    assert_eq!(faults(shader).len(), 1);
}

#[test]
fn no_shader_asks_for_a_slope_in_a_loop() {
    for source in [scene_source().unwrap(), include_str!("../shaders/post.wgsl").into(), include_str!("../shaders/cube.wgsl").into(), include_str!("../shaders/overlay.wgsl").into()] {
        assert_eq!(faults(&source), [""; 0]);
    }
}

#[test]
fn no_shader_writes_the_sample_mask_that_crashes_intel_drivers() {
    let module = wgsl::parse_str(&scene_source().unwrap()).unwrap();
    let mask = |binding: &Option<Binding>| matches!(binding, Some(Binding::BuiltIn(BuiltIn::SampleMask)));
    for entry in &module.entry_points {
        let Some(result) = &entry.function.result else { continue };
        let inside = matches!(&module.types[result.ty].inner, TypeInner::Struct { members, .. } if members.iter().any(|member| mask(&member.binding)));
        assert!(!inside && !mask(&result.binding), "{}", entry.name);
    }
}

#[test]
fn no_shader_raises_a_number_that_rounding_can_make_negative() {
    for entry in std::fs::read_dir("shaders").unwrap() {
        let path = entry.unwrap().path();
        for (number, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
            for (at, _) in line.match_indices("pow(1.0 - ") {
                let base = &line[at + "pow(1.0 - ".len()..];
                assert!(base.starts_with("clamp(") || base.starts_with("min("), "{}:{} {line}", path.display(), number + 1);
            }
        }
    }
}

#[test]
fn no_shader_straightens_a_direction_that_may_vanish() {
    let source = scene_source().unwrap();
    let risky: Vec<&str> = source.lines().filter(|line| line.contains("normalize(") && line.split("normalize(").skip(1).any(|rest| rest.contains(" * dot(") && rest.contains(" - "))).collect();
    assert!(risky.is_empty(), "{risky:#?}");
}
