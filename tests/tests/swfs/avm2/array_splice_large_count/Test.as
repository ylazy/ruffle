package {
    import flash.display.MovieClip;

    public class Test extends MovieClip {
        public function Test() {
            testCase("int.MAX_VALUE + 1", int.MAX_VALUE + 1);
            testCase("uint.MAX_VALUE", uint.MAX_VALUE);
            testCase("Infinity", Infinity);
            testCase("-Infinity", -Infinity);
            testCase("NaN", NaN);
            testCase("-1", -1);
            testCase("2.9", 2.9);
            testCase("undefined", undefined);
        }

        private function testCase(label:String, count:*):void {
            var a:Array = [1, 2, 3, 4];
            var removed:Array = a.splice(0, count);
            trace(label + ": removed=[" + removed + "] remaining=[" + a + "]");
        }
    }
}
