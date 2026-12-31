package flash.text.engine {
    import __ruffle__.stub_getter;
    import __ruffle__.stub_setter;
    import __ruffle__.stub_method;

    import flash.display.DisplayObject;
    import flash.display.DisplayObjectContainer;
    import flash.errors.IllegalOperationError;
    import flash.geom.Rectangle;
    import flash.ui.ContextMenu;

    // FIXME: None of the DisplayObjectContainer methods actually work on
    // the TextLine class in Ruffle, despite the methods working fine in FP-
    // however, it's unlikely that SWFs will actually attempt to add children
    // to a TextLine.
    [Ruffle(Abstract)]
    [API("662")]
    public final class TextLine extends DisplayObjectContainer {
        public static const MAX_LINE_WIDTH:int = 1000000;

        public var userData;

        public native function get rawTextLength():int;

        public native function get textBlockBeginIndex():int;

        public native function get specifiedWidth():Number;

        public native function get textBlock():TextBlock;

        public native function get ascent():Number;

        [API("670")]
        public function get totalAscent():Number {
            return this.ascent;
        }

        public native function get descent():Number;

        [API("670")]
        public function get totalDescent():Number {
            return this.descent;
        }

        [API("670")]
        public function get totalHeight():Number {
            return this.totalAscent + this.totalDescent;
        }

        public function get unjustifiedTextWidth():Number {
            return this.textWidth;
        }

        public native function get textWidth():Number;
        public native function get textHeight():Number;

        public native function get validity():String;
        public native function set validity(value:String):void;

        public function get hasGraphicElement():Boolean {
            stub_getter("flash.text.engine.TextLine", "hasGraphicElement");
            return false;
        }

        public native function get atomCount():int;

        public native function get previousLine():TextLine;
        public native function get nextLine():TextLine;

        public function getBaselinePosition(baseline:String):Number {
            if (baseline == null) {
                throw new TypeError("Error #2007: Parameter dominantBaseline must be non-null.", 2007);
            }

            // TODO: Flash also applies baselineZero to the ascent and descent,
            // the bounds and the rendering of the line, which still use the
            // roman baseline here.
            var position:Number = this.romanRelativeBaseline(baseline);
            return position - this.romanRelativeBaseline(this.getBaselineZero());
        }

        private native function getBaselineZero():String;

        private function romanRelativeBaseline(baseline:String):Number {
            switch (baseline) {
                case TextBaseline.ROMAN:
                    return 0;
                case TextBaseline.ASCENT:
                case TextBaseline.IDEOGRAPHIC_TOP:
                    return -this.ascent;
                case TextBaseline.DESCENT:
                case TextBaseline.IDEOGRAPHIC_BOTTOM:
                    return this.descent;
                case TextBaseline.IDEOGRAPHIC_CENTER:
                    return (this.descent - this.ascent) / 2;
                default:
                    throw new ArgumentError("Error #2008: Parameter dominantBaseline must be one of the accepted values.", 2008);
            }
        }

        public native function get hasTabs():Boolean;

        public native function getAtomIndexAtPoint(stageX:Number, stageY:Number):int;

        public native function getAtomIndexAtCharIndex(charIndex:int):int;

        public function getAtomBidiLevel(index:int):int {
            this.checkAtomIndex(index);
            stub_method("flash.text.engine.TextLine", "getAtomBidiLevel");
            return 0;
        }

        public native function getAtomBounds(index:int):Rectangle;

        public function getAtomCenter(index:int):Number {
            var bounds:Rectangle = this.getAtomBounds(index);
            return bounds.x + bounds.width / 2;
        }

        public function getAtomGraphic(index:int):DisplayObject {
            this.checkAtomIndex(index);
            stub_method("flash.text.engine.TextLine", "getAtomGraphic");
            return null;
        }

        public native function getAtomTextBlockBeginIndex(index:int):int;

        public native function getAtomTextBlockEndIndex(index:int):int;

        public function getAtomTextRotation(index:int):String {
            this.checkAtomIndex(index);
            stub_method("flash.text.engine.TextLine", "getAtomTextRotation");
            return TextRotation.ROTATE_0;
        }

        public native function getAtomWordBoundaryOnLeft(index:int):Boolean;

        internal function checkAtomIndex(index:int):void {
            if (index < 0 || index >= this.atomCount) {
                throw new RangeError("Error #2006: The supplied index is out of bounds.", 2006);
            }
        }

        // This function does nothing in Flash Player 32
        public function flushAtomData():void { }

        // Overrides

        override public function set contextMenu(cm:ContextMenu):void {
            Error.throwError(IllegalOperationError, 2181);
        }

        override public function set focusRect(value:Object):void {
            Error.throwError(IllegalOperationError, 2181);
        }

        override public function set tabChildren(value:Boolean):void {
            Error.throwError(IllegalOperationError, 2181);
        }

        override public function set tabEnabled(value:Boolean):void {
            Error.throwError(IllegalOperationError, 2181);
        }

        override public function set tabIndex(index:int):void {
            Error.throwError(IllegalOperationError, 2181);
        }

        // End of overrides
    }
}
