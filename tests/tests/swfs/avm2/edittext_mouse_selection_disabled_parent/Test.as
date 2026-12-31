package {
import flash.display.Sprite;
import flash.events.KeyboardEvent;
import flash.text.TextField;
import flash.text.TextFieldType;
import flash.text.TextFormat;
import flash.ui.Keyboard;

[SWF(width="320", height="160")]
public class Test extends Sprite {
    private var tf1:TextField;
    private var tf2:TextField;
    private var step:int = 0;

    public function Test() {
        var parentBox:Sprite = new Sprite();
        parentBox.mouseEnabled = false;
        addChild(parentBox);

        var fmt:TextFormat = new TextFormat("_sans", 20);

        tf1 = new TextField();
        tf1.x = 0;
        tf1.y = 0;
        tf1.width = 300;
        tf1.height = 60;
        tf1.type = TextFieldType.INPUT;
        tf1.selectable = true;
        tf1.defaultTextFormat = fmt;
        tf1.text = "Hello World Test";
        parentBox.addChild(tf1);

        tf2 = new TextField();
        tf2.x = 0;
        tf2.y = 80;
        tf2.width = 300;
        tf2.height = 60;
        tf2.type = TextFieldType.INPUT;
        tf2.selectable = true;
        tf2.mouseEnabled = false;
        tf2.defaultTextFormat = fmt;
        tf2.text = "Should Not Select";
        parentBox.addChild(tf2);

        stage.addEventListener(KeyboardEvent.KEY_DOWN, onKeyDown);
    }

    private function onKeyDown(e:KeyboardEvent):void {
        if (e.keyCode == Keyboard.ESCAPE) {
            if (step == 0) {
                trace("parent_disabled_selected: " + tf1.selectedText);
            } else if (step == 1) {
                trace("self_disabled_selected: " + tf2.selectedText);
            }
            step++;
        }
    }
}
}
