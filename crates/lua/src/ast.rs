//! The tree that the parser makes and the interpreter walks.
use crate::value::Value;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op { Add, Sub, Mul, Div, IDiv, Mod, Pow, Concat, Eq, Ne, Lt, Le, Gt, Ge, And, Or, BAnd, BOr, BXor, Shl, Shr }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Un { Neg, Not, Len, BNot }

pub enum Expr {
    Const(Value),
    Vararg,
    Local(u32),
    Up(u32),
    Global(Value),
    Index(Box<(Expr, Expr)>, u32),
    Call(Box<(Expr, Vec<Expr>)>, u32),
    Method(Box<(Expr, Value, Vec<Expr>)>, u32),
    Func(Rc<Proto>),
    Bin(Op, Box<(Expr, Expr)>, u32),
    Un(Un, Box<Expr>, u32),
    /// Positional items and keyed ones, in source order.
    Table(Vec<(Option<Expr>, Expr)>, u32),
    /// Parentheses cut multiple results down to one.
    Paren(Box<Expr>),
    /// One value or another.
    If(Vec<(Expr, Expr)>, Box<Expr>),
}

pub enum Stmt {
    Local(Vec<u32>, Vec<Expr>),
    LocalFunc(u32, Rc<Proto>),
    Assign(Vec<Expr>, Vec<Expr>),
    /// a += b
    Change(Op, Expr, Expr, u32),
    Call(Expr),
    Do(Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    Repeat(Vec<Stmt>, Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Vec<Stmt>),
    NumFor(u32, Box<(Expr, Expr, Option<Expr>)>, Vec<Stmt>, u32),
    GenFor(Vec<u32>, Vec<Expr>, Vec<Stmt>, u32),
    Return(Vec<Expr>),
    Break,
    Continue,
    /// Go on after the label with this number.
    Goto(u32),
    Label(u32),
}

pub enum UpSrc { Local(u32), Up(u32) }

pub struct Proto {
    pub params: u32,
    pub vararg: bool,
    pub slots: u32,
    /// Which slots inner functions share. Those live in cells.
    pub captured: Vec<bool>,
    pub ups: Vec<UpSrc>,
    pub body: Vec<Stmt>,
    pub name: String,
}
