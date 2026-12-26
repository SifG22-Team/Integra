//! El reloj del cálculo: corta una cuenta que tarda demasiado, esté donde esté.
//!
//! La sesión solo puede mirar la hora entre una orden y otra; una simplificación o un máximo
//! común divisor enormes pueden pasar minutos sin volver a ella. Por eso las piezas que más se
//! repiten (sumar, multiplicar, elevar, dividir polinomios, evaluar) llaman a [`tick`], que de
//! vez en cuando mira la hora y el botón «Parar». Si toca parar, la cuenta se abandona
//! desenrollando la pila hasta quien la empezó ([`guard`] o [`within`]); no es un fallo del
//! programa ni pasa por el aviso de los fallos.
//!
//! [`within`] sirve además para intentar un método caro con un presupuesto pequeño y seguir
//! con otra cosa si no acaba a tiempo.

use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Por qué se ha parado la cuenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Se ha pulsado «Parar».
    Cancelled,
    /// Se ha acabado el tiempo de la orden (o el presupuesto de [`within`]).
    TimeOut,
}

impl Stop {
    pub fn message(self) -> &'static str {
        match self {
            Stop::Cancelled => "Cálculo parado.",
            Stop::TimeOut => "El cálculo tarda demasiado y lo he parado.",
        }
    }
}

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static CANCEL: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    static TICKS: Cell<u32> = const { Cell::new(0) };
}

/// Cada cuántas llamadas a `tick` se mira la hora.
const EVERY: u32 = 128;

/// Un paso de cuenta. Fuera de una orden (sin fecha límite) no hace nada.
#[inline]
pub fn tick() {
    let n = TICKS.with(|t| {
        let n = t.get().wrapping_add(1);
        t.set(n);
        n
    });
    if n.is_multiple_of(EVERY) {
        check();
    }
}

/// Mira la hora y el botón «Parar» ahora mismo.
pub fn check() {
    if let Some(s) = expired() {
        resume_unwind(Box::new(s));
    }
}

/// ¿Hay que parar? (sin parar).
pub fn expired() -> Option<Stop> {
    if CANCEL.with(|c| c.borrow().as_ref().is_some_and(|c| c.load(Ordering::Relaxed))) {
        return Some(Stop::Cancelled);
    }
    DEADLINE.with(|d| d.get()).filter(|d| Instant::now() > *d).map(|_| Stop::TimeOut)
}

/// Lo que había antes, para dejarlo igual al salir (también si se sale desenrollando la pila).
struct Restore(Option<Instant>, Option<Arc<AtomicBool>>);

impl Drop for Restore {
    fn drop(&mut self) {
        DEADLINE.with(|d| d.set(self.0));
        CANCEL.with(|c| *c.borrow_mut() = self.1.take());
    }
}

fn restore_later() -> Restore {
    Restore(DEADLINE.with(|d| d.get()), CANCEL.with(|c| c.borrow().clone()))
}

/// Calcula `f` con una fecha límite y el botón «Parar» de la sesión.
pub fn guard<T>(deadline: Option<Instant>, cancel: Option<Arc<AtomicBool>>, f: impl FnOnce() -> T) -> Result<T, Stop> {
    let _restore = restore_later();
    DEADLINE.with(|d| d.set(deadline));
    CANCEL.with(|c| *c.borrow_mut() = cancel);
    catch(f)
}

/// Intenta `f` como mucho durante `budget`. `None` si no acaba a tiempo. Si lo que se acaba es
/// el tiempo de la orden entera, o se pulsa «Parar», se para todo, no solo `f`.
pub fn within<T>(budget: Duration, f: impl FnOnce() -> T) -> Option<T> {
    let restore = restore_later();
    let mine = Instant::now() + budget;
    DEADLINE.with(|d| d.set(Some(d.get().map_or(mine, |o| o.min(mine)))));
    let r = catch(f);
    drop(restore);
    match r {
        Ok(v) => Some(v),
        Err(_) => {
            check();
            None
        }
    }
}

fn catch<T>(f: impl FnOnce() -> T) -> Result<T, Stop> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => Ok(v),
        Err(p) => match p.downcast::<Stop>() {
            Ok(s) => Err(*s),
            Err(other) => resume_unwind(other),
        },
    }
}

/// Un número de cuenta (de anidamiento) que se descuenta solo al salir, aunque se salga
/// desenrollando la pila.
pub struct Level(&'static std::thread::LocalKey<Cell<u32>>);

impl Level {
    pub fn enter(key: &'static std::thread::LocalKey<Cell<u32>>) -> Level {
        key.with(|d| d.set(d.get() + 1));
        Level(key)
    }

    /// Cuántos hay abiertos, contando este.
    pub fn depth(&self) -> u32 {
        self.0.with(|d| d.get())
    }
}

impl Drop for Level {
    fn drop(&mut self) {
        self.0.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forever() -> u32 {
        loop {
            tick();
        }
    }

    #[test]
    fn corta_una_cuenta_sin_fin_y_deja_todo_como_estaba() {
        let t = Instant::now();
        assert_eq!(within(Duration::from_millis(30), forever), None);
        assert!(t.elapsed() < Duration::from_secs(5));
        assert_eq!(within(Duration::from_secs(5), || 7), Some(7));
        assert_eq!(expired(), None);
    }

    #[test]
    fn el_limite_de_fuera_manda() {
        let r = guard(Some(Instant::now() + Duration::from_millis(30)), None, || {
            let _ = within(Duration::from_secs(60), forever);
            "no se llega aquí"
        });
        assert_eq!(r, Err(Stop::TimeOut));
    }

    #[test]
    fn parar_a_mano() {
        let c = Arc::new(AtomicBool::new(true));
        assert_eq!(guard(None, Some(c), forever), Err(Stop::Cancelled));
    }
}
