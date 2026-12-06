Feature: Edit the seed on the New Puzzle screen
  @browser
  Scenario: Keep editing after a rejected paste
    Given the New Puzzle screen is open
    And I have entered the seed "example-seed"
    And the browser rejects clipboard reads
    When I press Paste
    Then the browser attempted to read the clipboard once
    And the seed field displays "example-seed"
    When I type "x"
    Then the seed field displays "example-seedx"

  Scenario: Start a puzzle with a pasted seed edit
    Given the New Puzzle screen is open
    And I have entered the seed "example-seed"
    And the clipboard contains "-pasted"
    When I press Paste
    Then the seed field displays "example-seed-pasted"
    When I type "x"
    Then the seed field displays "example-seed-pastedx"
    When I choose Start
    Then the Game screen is shown
    And the seed "example-seed-pastedx" is displayed
