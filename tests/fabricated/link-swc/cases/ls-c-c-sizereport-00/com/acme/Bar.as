package com.acme {
  public class Bar {
    public var foo:Foo;
    public function Bar() { foo = new Foo(); }
    public function twice(s:String):String { return foo.hello(s) + foo.hello(s); }
  }
}
