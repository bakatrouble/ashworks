package
{
    import missing.NoSuchClass;
    public class Main
    {
        public function run():void
        {
            var x:NoSuchClass = new NoSuchClass();
            var y:int = "not an int";
            Broken.badSyntax();
        }
    }
}
