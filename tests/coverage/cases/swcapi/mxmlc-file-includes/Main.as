package {
    import p.q.Def;

    public class Main {
        include "Frag.as";

        public function Main() {
            var d:Def = new Def();
            trace(value + d.id);
        }
    }
}
