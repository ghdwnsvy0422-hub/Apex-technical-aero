use apex::workshop::Workshop;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn wait<T: Send + 'static>(workshop: &mut Workshop<T>) -> (usize, Option<T>) {
    let started = Instant::now();
    loop {
        if let Some(made) = workshop.take() {
            return made;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "nothing was made");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn asking_does_not_wait_for_the_work() {
    let (finish, held) = channel::<()>();
    let held = Mutex::new(held);
    let mut workshop = Workshop::new(move |team| {
        held.lock().unwrap().recv().unwrap();
        team * 10
    });
    workshop.ask(4);
    assert!(workshop.take().is_none());
    finish.send(()).unwrap();
    assert_eq!(wait(&mut workshop), (4, Some(40)));
}

#[test]
fn flicking_through_the_teams_makes_one_at_a_time() {
    let made = Arc::new(Mutex::new(Vec::new()));
    let (finish, held) = channel::<()>();
    let (held, noted) = (Mutex::new(held), made.clone());
    let mut workshop = Workshop::new(move |team| {
        noted.lock().unwrap().push(team);
        held.lock().unwrap().recv().unwrap();
        team
    });
    for team in 0..11 {
        workshop.ask(team);
    }
    finish.send(()).unwrap();
    assert_eq!(wait(&mut workshop).0, 0);
    workshop.ask(10);
    finish.send(()).unwrap();
    assert_eq!(wait(&mut workshop).0, 10);
    assert_eq!(*made.lock().unwrap(), [0, 10]);
}

#[test]
fn a_failed_car_is_reported_instead_of_waited_for() {
    let mut workshop = Workshop::new(|team| if team == 3 { panic!("spoiled") } else { team });
    workshop.ask(3);
    assert_eq!(wait(&mut workshop), (3, None));
    workshop.ask(5);
    assert_eq!(wait(&mut workshop), (5, Some(5)));
}
