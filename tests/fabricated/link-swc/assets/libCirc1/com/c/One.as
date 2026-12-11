package com.c {
  public class One {
    public var two:Two;
    public function One() { two = new Two(); }
    public function name():String { return "one+" + two.name(); }
  }
}
