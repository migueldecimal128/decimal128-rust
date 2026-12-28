// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// ASCII byte constants used by the parse, print and codec text paths. The names
// (ascii_*) are the same in every port, so the case-sensitive A/a distinction
// survives. Powers of ten are not here: every power is read through the
// pow10_128_dw0/pow10_128_dw1 dword surface of the Primitive tables.
//
//     0 1 2 3 4 5 6 7 8 9 A B C D E F
// 2  SP ! " # $ % & ' ( ) * + , - . /
// 3   0 1 2 3 4 5 6 7 8 9 : ; < = > ?
// 4   @ A B C D E F G H I J K L M N O
// 5   P Q R S T U V W X Y Z [ \ ] ^ _
// 6   ` a b c d e f g h i j k l m n o
// 7   p q r s t u v w x y z { | } ~ DEL
//
// In Rust: the lowercase names need the tier's allowance of non_upper_case_globals.

pub(crate) const ascii_minus: u8 = 0x2D;
pub(crate) const ascii_plus: u8 = 0x2B;
pub(crate) const ascii_dot: u8 = 0x2E;
pub(crate) const ascii_underbar: u8 = 0x5F;
pub(crate) const ascii_lParen: u8 = 0x28;
pub(crate) const ascii_rParen: u8 = 0x29;
pub(crate) const ascii_lSquare: u8 = 0x5B;
pub(crate) const ascii_rSquare: u8 = 0x5D;
pub(crate) const ascii_lCurly: u8 = 0x7B;
pub(crate) const ascii_rCurly: u8 = 0x7D;
pub(crate) const ascii_lAngle: u8 = 0x3C;
pub(crate) const ascii_rAngle: u8 = 0x3E;

pub(crate) const ascii_0: u8 = 0x30;
pub(crate) const ascii_1: u8 = 0x31;
pub(crate) const ascii_2: u8 = 0x32;
pub(crate) const ascii_3: u8 = 0x33;
pub(crate) const ascii_4: u8 = 0x34;
pub(crate) const ascii_5: u8 = 0x35;
pub(crate) const ascii_6: u8 = 0x36;
pub(crate) const ascii_7: u8 = 0x37;
pub(crate) const ascii_8: u8 = 0x38;
pub(crate) const ascii_9: u8 = 0x39;

pub(crate) const ascii_A: u8 = 0x41;
pub(crate) const ascii_B: u8 = 0x42;
pub(crate) const ascii_C: u8 = 0x43;
pub(crate) const ascii_D: u8 = 0x44;
pub(crate) const ascii_E: u8 = 0x45;
pub(crate) const ascii_F: u8 = 0x46;
pub(crate) const ascii_G: u8 = 0x47;
pub(crate) const ascii_H: u8 = 0x48;
pub(crate) const ascii_I: u8 = 0x49;
pub(crate) const ascii_J: u8 = 0x4A;
pub(crate) const ascii_K: u8 = 0x4B;
pub(crate) const ascii_L: u8 = 0x4C;
pub(crate) const ascii_M: u8 = 0x4D;
pub(crate) const ascii_N: u8 = 0x4E;
pub(crate) const ascii_O: u8 = 0x4F;
pub(crate) const ascii_P: u8 = 0x50;
pub(crate) const ascii_Q: u8 = 0x51;
pub(crate) const ascii_R: u8 = 0x52;
pub(crate) const ascii_S: u8 = 0x53;
pub(crate) const ascii_T: u8 = 0x54;
pub(crate) const ascii_U: u8 = 0x55;
pub(crate) const ascii_V: u8 = 0x56;
pub(crate) const ascii_W: u8 = 0x57;
pub(crate) const ascii_X: u8 = 0x58;
pub(crate) const ascii_Y: u8 = 0x59;
pub(crate) const ascii_Z: u8 = 0x5A;

pub(crate) const ascii_a: u8 = 0x61;
pub(crate) const ascii_b: u8 = 0x62;
pub(crate) const ascii_c: u8 = 0x63;
pub(crate) const ascii_d: u8 = 0x64;
pub(crate) const ascii_e: u8 = 0x65;
pub(crate) const ascii_f: u8 = 0x66;
pub(crate) const ascii_g: u8 = 0x67;
pub(crate) const ascii_h: u8 = 0x68;
pub(crate) const ascii_i: u8 = 0x69;
pub(crate) const ascii_j: u8 = 0x6A;
pub(crate) const ascii_k: u8 = 0x6B;
pub(crate) const ascii_l: u8 = 0x6C;
pub(crate) const ascii_m: u8 = 0x6D;
pub(crate) const ascii_n: u8 = 0x6E;
pub(crate) const ascii_o: u8 = 0x6F;
pub(crate) const ascii_p: u8 = 0x70;
pub(crate) const ascii_q: u8 = 0x71;
pub(crate) const ascii_r: u8 = 0x72;
pub(crate) const ascii_s: u8 = 0x73;
pub(crate) const ascii_t: u8 = 0x74;
pub(crate) const ascii_u: u8 = 0x75;
pub(crate) const ascii_v: u8 = 0x76;
pub(crate) const ascii_w: u8 = 0x77;
pub(crate) const ascii_x: u8 = 0x78;
pub(crate) const ascii_y: u8 = 0x79;
pub(crate) const ascii_z: u8 = 0x7A;
