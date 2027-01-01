# frozen_string_literal: true

module Eikopixel
  # Ruby hook for the crate's `ToNativeSurface` trait: a format model includes
  # this module and implements `#to_native_surface`, returning a
  # `Eikopixel::Surface` that keeps the format's native channel layout (bit
  # depth, colour type, palette), or raising `Eikopixel::LossError` carrying
  # the `Eikopixel::LossReport`.
  module ToNativeSurface
    def to_native_surface
      raise NotImplementedError,
            "#{self.class} must implement #to_native_surface"
    end
  end

  # Ruby hook for the crate's `ToAnimation` trait: a format model includes
  # this module and implements `#to_animation`, returning an
  # `Eikopixel::Animation` for a multi-frame source, `nil` for a single-frame
  # source, or raising `Eikopixel::LossError` when the source is malformed or
  # undecodable.
  module ToAnimation
    def to_animation
      raise NotImplementedError,
            "#{self.class} must implement #to_animation"
    end
  end
end
