# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel do
  describe "ToNativeSurface hook" do
    let(:model) do
      Class.new do
        include Eikopixel::ToNativeSurface

        def to_native_surface
          Eikopixel::Surface.from_gray16(1, 1, [0, 1])
        end
      end.new
    end

    it "is a mixin Module defining to_native_surface" do
      expect(Eikopixel::ToNativeSurface).to be_a(Module)
      expect(Eikopixel::ToNativeSurface.instance_methods(false))
        .to include(:to_native_surface)
    end

    it "raises NotImplementedError without an implementation" do
      unimplemented = Class.new { include Eikopixel::ToNativeSurface }.new

      expect { unimplemented.to_native_surface }
        .to raise_error(NotImplementedError,
                        /must implement #to_native_surface/)
    end

    it "projects a format model to a native Surface" do
      surface = model.to_native_surface

      expect(surface).to be_a(Eikopixel::Surface)
      expect(surface.color_type).to eq(:gray16)
      expect(surface.gray16_pixels).to eq("\x00\x01".b)
    end
  end

  describe "ToAnimation hook" do
    let(:single_frame_model) do
      Class.new do
        include Eikopixel::ToAnimation

        def to_animation
          nil
        end
      end.new
    end
    let(:multi_frame_model) do
      Class.new do
        include Eikopixel::ToAnimation

        def to_animation
          surface = Eikopixel::Surface.from_rgba8(1, 1, [1, 2, 3, 4])
          Eikopixel::Animation.new(1, 1)
            .with_frame(Eikopixel::Frame.new(surface))
        end
      end.new
    end

    it "is a mixin Module defining to_animation" do
      expect(Eikopixel::ToAnimation).to be_a(Module)
      expect(Eikopixel::ToAnimation.instance_methods(false))
        .to include(:to_animation)
    end

    it "raises NotImplementedError without an implementation" do
      unimplemented = Class.new { include Eikopixel::ToAnimation }.new

      expect { unimplemented.to_animation }
        .to raise_error(NotImplementedError, /must implement #to_animation/)
    end

    it "lets a single-frame model answer nil" do
      expect(single_frame_model.to_animation).to be_nil
    end

    it "projects a multi-frame model to an Animation" do
      animation = multi_frame_model.to_animation

      expect(animation).to be_a(Eikopixel::Animation)
      expect(animation.frame_count).to eq(1)
      expect(animation.frames.first.surface).to eq(
        Eikopixel::Surface.from_rgba8(1, 1, [1, 2, 3, 4]),
      )
    end
  end
end
