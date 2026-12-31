package {
import flash.display.Sprite;
import flash.events.TextEvent;

public class Test extends Sprite {
    public function Test() {
        var target:Sprite = new Sprite();
        target.graphics.beginFill(0xFFFFFF);
        target.graphics.drawRect(0, 0, 100, 30);
        target.graphics.endFill();
        addChild(target);

        target.addEventListener(TextEvent.TEXT_INPUT, function(e:TextEvent):void {
            trace("textInput: \"" + e.text + "\" bubbles=" + e.bubbles + " cancelable=" + e.cancelable);
        });

        stage.focus = target;
    }
}
}
