package {
    import flash.display.Sprite;

    public class BuildersMain extends Sprite {
        private var priv:int = 2;
        protected var prot:String = "p";
        internal var inter:Boolean = true;
        public static var stat:int = 3;
        private static const SCONST:int = 4;
        internal var nsVar:int = 5;

        public function BuildersMain() {
            priv = pkgLocal(SCONST) + (inter ? 1 : 0) + nsVar;
            trace(prot, stat);
        }

        private function pkgLocal(a:int = 1, ...rest):int { return a + rest.length; }
        public function get g():int { return priv; }
        public function set g(v:int):void { priv = v; }
        private function helper(x:Vector.<Vector.<int>>):Vector.<Vector.<int>> { return x; }
        public function useAll():void { helper(new Vector.<Vector.<int>>()); (void 0); }
    }
}
