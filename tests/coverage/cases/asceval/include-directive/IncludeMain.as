package {
public class IncludeMain {
    include "inc.as";
    public function run():int { return helper() + nested(); }
}
}
