package {
public class Stack1 {
public static function run():String {
try {
throw new Error("s");
} catch (e:Error) {
return "caught";
}
}
}
}
